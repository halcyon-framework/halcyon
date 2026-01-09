// RFC-HAL-108: TextArea Demo
// Validates: multi-line editing, vertical scrolling, selection across lines
// RFC-HAL-018: Uses App + Screen pattern

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::widgets::text_area::TextArea;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== TextArea Multi-Line Demo ===");
    println!("Features:");
    println!("  - Type text with Enter for newlines");
    println!("  - Arrow keys for navigation (Up/Down/Left/Right)");
    println!("  - Shift+Arrow for selection");
    println!("  - Cmd/Ctrl+A to select all");
    println!("  - Cmd/Ctrl+C/X/V for copy/cut/paste");
    println!("  - Cmd/Ctrl+Z for undo, Shift+Cmd+Z for redo");
    println!("  - Mouse click/drag to select");
    println!("  - Double-click to select word");
    println!("  - Triple-click to select line");
    println!("  - Scroll with trackpad/mousewheel");
    println!("Press Escape to exit");
    println!("================================\n");

    let app = App::new(AppConfig::new("TextArea Demo").with_size(700.0, 500.0));
    app.run(TextAreaDemoScreen::new());
}

struct TextAreaDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl TextAreaDemoScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for TextAreaDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Root: vertical Flex column
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(16.0)));

        // Top padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 0);

        // Title
        cx.tree.add_child(
            root,
            Box::new(Label::new("TextArea Demo - Multi-Line Plain Text Editor")),
            None,
            1,
        );

        // Main content row with margins
        let content_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(0.0)), None, 2);
        cx.tree.set_flex(content_row, FlexParams::flexible(1.0));

        // Left margin
        cx.tree.add_child(
            content_row,
            Box::new(FixedSpacer::horizontal(24.0)),
            None,
            0,
        );

        // TextArea with sample content (enough to require scrolling)
        let sample_text = "Welcome to TextArea!\n\
            \n\
            This is a multi-line text editor that supports:\n\
            - Typing and editing across multiple lines\n\
            - Vertical scrolling when content exceeds viewport\n\
            - Selection with mouse drag or Shift+Arrow keys\n\
            - Copy, Cut, and Paste operations\n\
            - Undo and Redo\n\
            \n\
            Try scrolling down to see more content.\n\
            \n\
            Lorem ipsum dolor sit amet, consectetur adipiscing elit. \
            Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. \
            Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris.\n\
            \n\
            Press Enter to insert new lines.\n\
            Use Backspace to delete backwards.\n\
            Use Delete to delete forwards.\n\
            \n\
            === Additional Content for Scrollbar Testing ===\n\
            \n\
            Line 1: The quick brown fox jumps over the lazy dog.\n\
            Line 2: Pack my box with five dozen liquor jugs.\n\
            Line 3: How vexingly quick daft zebras jump!\n\
            Line 4: The five boxing wizards jump quickly.\n\
            Line 5: Sphinx of black quartz, judge my vow.\n\
            \n\
            Line 6: Two driven jocks help fax my big quiz.\n\
            Line 7: The jay, pig, fox, zebra and my wolves quack!\n\
            Line 8: Sympathizing would fix Quaker objectives.\n\
            Line 9: A wizard's job is to vex chumps quickly in fog.\n\
            Line 10: Watch Jeopardy, Alex Trebek's fun TV quiz game.\n\
            \n\
            Line 11: By Jove, my quick study of lexicography won a prize!\n\
            Line 12: Crazy Frederick bought many very exquisite opal jewels.\n\
            Line 13: Sixty zippers were quickly picked from the woven jute bag.\n\
            Line 14: A quick movement of the enemy will jeopardize six gunboats.\n\
            Line 15: The job requires extra pluck and zeal from every young wage earner.\n\
            \n\
            Line 16: Just keep examining every low bid quoted for zinc etchings.\n\
            Line 17: How razorback-jumping frogs can level six piqued gymnasts!\n\
            Line 18: Cozy lummox gives smart squid who asks for job pen.\n\
            Line 19: Adjusting quiver and bow, Zompyc killed the fox.\n\
            Line 20: My faxed joke won a pager in the cable TV quiz show.\n\
            \n\
            === End of Sample Content ===";

        let text_area_node = cx.tree.add_child(
            content_row,
            Box::new(
                TextArea::new()
                    .with_text(sample_text)
                    .with_placeholder("Enter text..."),
            ),
            None,
            1,
        );
        cx.tree.set_flex(text_area_node, FlexParams::flexible(1.0));

        // Right margin
        cx.tree.add_child(
            content_row,
            Box::new(FixedSpacer::horizontal(24.0)),
            None,
            2,
        );

        // Help text
        let help_text = "Escape to exit | Up/Down to navigate lines | Cmd/Ctrl+Z to undo";
        cx.tree
            .add_child(root, Box::new(Label::new(help_text)), None, 3);

        // Bottom padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 4);

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            if matches!(key_code, KeyCode::Escape) {
                println!("Escape pressed, exiting...");
                cx.request_exit();
                return true;
            }
        }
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
