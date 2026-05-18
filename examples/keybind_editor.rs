// SPEC-HAL-329: KeybindEditor Demo
// SPEC-HAL-018: Uses App + Screen pattern
//
// Demo Law (DAEDALUS.md §4 Hard Law 12): handle_input returns false for all
// events. The demo does NOT consume Escape. The framework owns Escape for
// capture release and focus reset.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::runtime::actions::Shortcut;
use halcyon::widgets::{ConflictInfo, KeybindEditor};
use std::cell::RefCell;
use std::rc::Rc;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== KeybindEditor Demo ===");
    println!("Features:");
    println!("  - Click the editor or Tab to focus, then i / Enter to capture");
    println!("  - In capture mode: press any key combination to bind");
    println!("  - Escape exits capture WITHOUT committing (value unchanged)");
    println!("  - Tab in capture: framework moves focus, NO commit");
    println!("  - Ctrl+S triggers a synthetic conflict warning");
    println!("Press Escape (outside capture) to release focus; close window to exit.");
    println!("==========================\n");

    let app = App::new(AppConfig::new("KeybindEditor Demo").with_size(420.0, 280.0));
    app.run(KeybindEditorDemoScreen::new());
}

struct KeybindEditorDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
    commit_count: Rc<RefCell<u32>>,
}

impl KeybindEditorDemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
            commit_count: Rc::new(RefCell::new(0)),
        }
    }
}

impl Screen for KeybindEditorDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(12.0)));

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(20.0)), None, 0);

        cx.tree
            .add_child(root, Box::new(Label::new("KeybindEditor Demo")), None, 1);

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(8.0)), None, 2);

        let content = cx
            .tree
            .add_child(root, Box::new(Flex::column().with_spacing(10.0)), None, 3);

        // 1. Unbound editor.
        cx.tree
            .add_child(content, Box::new(Label::new("Unbound:")), None, 0);
        let count_1 = self.commit_count.clone();
        let editor_1 = KeybindEditor::new()
            .with_placeholder("(no binding)")
            .on_change(move |v| {
                let mut c = count_1.borrow_mut();
                *c += 1;
                println!("[CALLBACK #1] bound = {:?} (total commits: {})", v, *c);
            });
        cx.tree.add_child(content, Box::new(editor_1), None, 1);

        cx.tree
            .add_child(content, Box::new(FixedSpacer::vertical(4.0)), None, 2);

        // 2. Pre-bound editor.
        cx.tree.add_child(
            content,
            Box::new(Label::new("Pre-bound (Ctrl+Shift+S):")),
            None,
            3,
        );
        let initial = Shortcut::ctrl_shift(KeyCode::Character('S'));
        let count_2 = self.commit_count.clone();
        let editor_2 = KeybindEditor::new()
            .with_value(Some(initial))
            .on_change(move |v| {
                let mut c = count_2.borrow_mut();
                *c += 1;
                println!("[CALLBACK #2] rebound = {:?} (total commits: {})", v, *c);
            });
        cx.tree.add_child(content, Box::new(editor_2), None, 4);

        cx.tree
            .add_child(content, Box::new(FixedSpacer::vertical(4.0)), None, 5);

        // 3. Editor with synthetic conflict callback.
        cx.tree.add_child(
            content,
            Box::new(Label::new("With conflict check (Ctrl+S → conflict):")),
            None,
            6,
        );
        let count_3 = self.commit_count.clone();
        let editor_3 = KeybindEditor::new()
            .with_placeholder("(no binding)")
            .with_conflict_check(|s| {
                // Synthetic: Ctrl+S clashes with a hypothetical Save action.
                let ctrl_s_lower =
                    Shortcut::new(KeyCode::Character('s'), true, false, false, false);
                let ctrl_s_upper =
                    Shortcut::new(KeyCode::Character('S'), true, false, false, false);
                if s == ctrl_s_lower || s == ctrl_s_upper {
                    Some(ConflictInfo {
                        message: "Already bound to: Save".into(),
                    })
                } else {
                    None
                }
            })
            .on_change(move |v| {
                let mut c = count_3.borrow_mut();
                *c += 1;
                println!("[CALLBACK #3] bound = {:?} (total commits: {})", v, *c);
            });
        cx.tree.add_child(content, Box::new(editor_3), None, 7);

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 4);

        cx.tree.add_child(
            root,
            Box::new(Label::new(
                "Tab to focus | i or Enter to capture | Escape cancels | close window to exit",
            )),
            None,
            5,
        );

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(12.0)), None, 6);

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        // DEMO LAW (DAEDALUS.md Hard Law 12): demos do not consume any input.
        // The framework owns Escape (capture release / focus reset), Tab
        // (focus traversal), and all other framework keys.
        false
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
