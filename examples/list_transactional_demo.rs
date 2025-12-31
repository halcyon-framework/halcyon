// RFC-HAL-136: Transactional Selection Demo
//
// Demonstrates transactional selection semantics:
// - Space toggles focused item in working selection
// - Shift+Arrow extends range selection (merges with existing)
// - ESC cancels transaction (restores committed selection)
// - Enter activates focused item (does NOT commit)
// - 'C' key: COMMIT - finalizes working selection
//
// INV-SEL-TXN-POINTER-1: Plain click MUST NOT mutate working selection.
// INV-SEL-TXN-KBD-1: Arrow keys move focus only.
// INV-SEL-TXN-KBD-2: Space toggles focused item in working selection.
// INV-SEL-TXN-KBD-5: Enter MUST NOT commit unless explicitly bound.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::layout::{Alignment, FlexParams};
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::NodeId;
use halcyon::widgets::fixed_spacer::FixedSpacer;
use halcyon::widgets::flex::Flex;
use halcyon::widgets::label::Label;
use halcyon::widgets::list::{List, SlotFactory, demo::VirtualizedSlot};
use halcyon::widgets::list_state::{SelectionInteractionModel, SelectionMode};
use halcyon::widgets::scroll_area::ScrollArea;
use std::cell::RefCell;
use std::rc::Rc;

const ITEM_HEIGHT: f32 = 32.0;
const ITEM_COUNT: usize = 50;
const INITIAL_WIDTH: f32 = 500.0;
const INITIAL_HEIGHT: f32 = 500.0;

// HAL_DEBUG_SCROLL: Fixed heights of header/footer elements (for diagnostic reference)
// Header: FixedSpacer(8) + Label(~18) + Label(~18) + FixedSpacer(4) = ~48px
// Footer: Label(~18) + FixedSpacer(4) + Label(~18) + FixedSpacer(8) = ~48px
// Flex spacing: 8.0 * (num_children - 1) = 8.0 * 7 = 56px
// Total overhead: ~48 + ~48 + 56 = ~152px
// Expected ScrollArea height at 500px window: ~348px

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== RFC-HAL-136 Transactional Selection Demo ===");
    println!();
    println!("Interaction:");
    println!("  - Arrow keys: Move focus (selection unchanged)");
    println!("  - Shift+Arrow: Extend range selection (merges with existing)");
    println!("  - Space: Toggle focused item in working selection");
    println!("  - Enter: Activate focused item (no commit)");
    println!("  - 'C' key: COMMIT - finalize working selection");
    println!("  - ESC: Cancel transaction (restore committed)");
    println!("  - Click: Focus only (selection unchanged)");
    println!();
    println!("Close window to exit");
    println!("==================================================");

    let app = App::new(
        AppConfig::new("Transactional Selection Demo").with_size(INITIAL_WIDTH, INITIAL_HEIGHT),
    );
    app.run(TransactionalDemo::new());
}

struct TransactionalDemo {
    built: bool,
    placeholder: Label,
    status_text: Rc<RefCell<String>>,
    list_id: Option<NodeId>,
    pending_commit: Rc<RefCell<bool>>,
}

impl TransactionalDemo {
    fn new() -> Self {
        Self {
            built: false,
            placeholder: Label::new(""),
            status_text: Rc::new(RefCell::new("Transaction not started".to_string())),
            list_id: None,
            pending_commit: Rc::new(RefCell::new(false)),
        }
    }
}

impl Screen for TransactionalDemo {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            // Check for pending commit on rebuild
            if *self.pending_commit.borrow() {
                *self.pending_commit.borrow_mut() = false;
                if let Some(list_id) = self.list_id {
                    if let Some(node) = cx.tree.node_mut(list_id) {
                        if let Some(list) = node.widget.as_any_mut().downcast_mut::<List>() {
                            if let Some(committed) = list.commit_transaction() {
                                println!("[COMMIT] Committed selection: {:?}", committed);
                                // Start a new transaction for continued interaction
                                list.begin_transaction();
                                println!("[TRANSACTION] New transaction started");
                            }
                        }
                    }
                }
            }
            return &mut self.placeholder;
        }
        self.built = true;

        // Root column
        let root = cx.mount_child(Box::new(
            Flex::column()
                .with_spacing(8.0)
                .with_align_items(Alignment::Stretch),
        ));

        // Title
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(8.0)), None, 0);
        cx.tree.add_child(
            root,
            Box::new(Label::new("Transactional Selection Demo")),
            None,
            1,
        );

        // Instructions
        cx.tree.add_child(
            root,
            Box::new(Label::new(
                "Space=toggle | Enter=activate | ESC=cancel | C=commit",
            )),
            None,
            2,
        );
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(4.0)), None, 3);

        // Create transactional List
        let status_text = self.status_text.clone();
        let mut list = List::new(SelectionMode::Multi)
            .on_selection_changed(move |selection| {
                let count = selection.len();
                *status_text.borrow_mut() = format!("Working selection: {} items", count);
                println!("[SELECTION] Working selection changed: {:?}", selection);
            })
            .on_activate(move |index| {
                println!("[ACTIVATE] Item {} activated (no commit)", index);
            });

        list.set_item_count(ITEM_COUNT);
        list.set_item_height(ITEM_HEIGHT);
        list.set_interaction_model(SelectionInteractionModel::Transactional);

        // Slot factory
        let slot_factory: SlotFactory =
            Rc::new(|slot_idx, height| Box::new(VirtualizedSlot::new(slot_idx, height)));
        list.set_slot_factory(slot_factory);

        // ScrollArea + List
        // INV-SCROLL-VIEWPORT-1: ScrollArea must expand to fill remaining space after header/footer.
        // Without FlexParams::flexible(1.0), ScrollArea won't properly fill the available height,
        // causing viewport/content mismatch and all downstream scroll bugs.
        // RFC-HAL-154: Use new_unwired() for deferred wiring pattern
        let scroll_area = ScrollArea::new_unwired()
            .with_content_size(INITIAL_WIDTH - 40.0, ITEM_COUNT as f32 * ITEM_HEIGHT);
        let scroll_area_id = cx.tree.add_child(root, Box::new(scroll_area), None, 4);
        cx.tree.set_flex(scroll_area_id, FlexParams::flexible(1.0));

        let list_id = cx.tree.add_child(scroll_area_id, Box::new(list), None, 0);

        // RFC-HAL-154: Deferred wiring phase — NodeIds exist, layout not started
        if let Some(node) = cx.tree.node_mut(scroll_area_id) {
            if let Some(scroll_area) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                scroll_area.wire_content(list_id);
            }
        }

        // RFC-HAL-154: Wire List's node_id for dynamic slot creation
        if let Some(node) = cx.tree.node_mut(list_id) {
            if let Some(list) = node.widget.as_any_mut().downcast_mut::<List>() {
                list.wire_self_node_id(list_id);
                // Begin transaction immediately
                list.begin_transaction();
                println!("[TRANSACTION] Started");
            }
        }

        // Store list_id for commit handling
        self.list_id = Some(list_id);

        // Action hints
        cx.tree.add_child(
            root,
            Box::new(Label::new(
                "[Space]=toggle [Shift+Arrow]=range [C]=COMMIT [Esc]=cancel",
            )),
            None,
            5,
        );

        // Status row
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(4.0)), None, 6);
        cx.tree.add_child(
            root,
            Box::new(Label::new("Status: Transaction active")),
            None,
            7,
        );
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(8.0)), None, 8);

        tracing::info!("Built: Transactional list with {} items", ITEM_COUNT);

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        // 'C' key: Set pending commit flag, mark rebuild to process it
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            if matches!(key_code, KeyCode::Character('c') | KeyCode::Character('C')) {
                *self.pending_commit.borrow_mut() = true;
                println!("[COMMIT REQUESTED] Will process on next frame");
                return true;
            }
        }
        // RFC-HAL-135/136: Do NOT consume ESC here.
        // ESC is routed to List which cancels transaction if active.
        false
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {}

    fn take_rebuild_flag(&mut self) -> bool {
        // Request rebuild if commit is pending
        *self.pending_commit.borrow()
    }
}
