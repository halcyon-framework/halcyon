// Theme Toggle Demo
// Demonstrates runtime dark/light theme switching.
// Press T to toggle theme. Press Escape to exit.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::theme::Theme;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::replace_widget;
use halcyon::widgets::button::Button;
use halcyon::widgets::checkbox::Checkbox;
use halcyon::widgets::progress_bar::ProgressBar;
use halcyon::widgets::radio_button::RadioButton;
use halcyon::widgets::radio_group::RadioId;
use halcyon::widgets::slider::Slider;
use halcyon::widgets::switch::Switch;
use halcyon::widgets::text_field::TextField;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== Theme Toggle Demo ===");
    println!("Press T to toggle between light and dark theme");
    println!("Press Escape to exit");
    println!("=========================\n");

    let app = App::new(
        AppConfig::new("Theme Toggle Demo")
            .with_size(480.0, 600.0)
            .with_theme(Theme::dark()),
    );
    app.run(ThemeToggleScreen::new());
}

struct ThemeToggleScreen {
    needs_rebuild: bool,
    placeholder: Label,
    is_dark: bool,
}

impl ThemeToggleScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
            is_dark: true,
        }
    }
}

impl Screen for ThemeToggleScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(12.0)));

        // Top padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(20.0)), None, 0);

        // Title
        let theme_name = if self.is_dark {
            "Dark Theme"
        } else {
            "Light Theme"
        };
        cx.tree.add_child(
            root,
            Box::new(Label::new(format!("Theme Toggle Demo — {}", theme_name))),
            None,
            1,
        );

        // Help text
        cx.tree.add_child(
            root,
            Box::new(Label::new(
                "Press T to toggle theme | Tab to navigate | Escape to exit",
            )),
            None,
            2,
        );

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(8.0)), None, 3);

        // Content column
        let content = cx
            .tree
            .add_child(root, Box::new(Flex::column().with_spacing(10.0)), None, 4);

        // Button
        let btn_placeholder =
            cx.tree
                .add_child(content, Box::new(Label::new("placeholder")), None, 0);
        let btn_label =
            cx.tree
                .add_child(btn_placeholder, Box::new(Label::new("Click Me")), None, 0);
        replace_widget!(
            cx.tree,
            btn_placeholder,
            Button::new(btn_label).with_padding(12.0)
        );

        // Checkboxes
        cx.tree.add_child(
            content,
            Box::new(Checkbox::new().with_label("Enable feature")),
            None,
            1,
        );
        cx.tree.add_child(
            content,
            Box::new(Checkbox::checked(true).with_label("Auto-save")),
            None,
            2,
        );

        // Radio buttons
        let radio_col =
            cx.tree
                .add_child(content, Box::new(Flex::column().with_spacing(4.0)), None, 3);
        cx.tree.add_child(
            radio_col,
            Box::new(RadioButton::with_label(RadioId(0), "Option A")),
            None,
            0,
        );
        cx.tree.add_child(
            radio_col,
            Box::new(RadioButton::with_label(RadioId(1), "Option B")),
            None,
            1,
        );

        // Switch
        cx.tree.add_child(
            content,
            Box::new(Switch::on(true).with_label("Dark mode")),
            None,
            4,
        );

        // Text field
        cx.tree
            .add_child(content, Box::new(TextField::new()), None, 5);

        // Slider
        cx.tree.add_child(
            content,
            Box::new(Slider::new(0.0, 100.0).with_value(65.0)),
            None,
            6,
        );

        // Progress bar
        cx.tree.add_child(
            content,
            Box::new(ProgressBar::new().with_value(0.72)),
            None,
            7,
        );

        // Status label
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(12.0)), None, 5);
        cx.tree.add_child(
            root,
            Box::new(Label::new(
                "Shadows, borders, and focus rings adapt to theme",
            )),
            None,
            6,
        );

        // Bottom padding
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(20.0)), None, 7);

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        match event {
            FusedInputEvent::KeyDown { key_code, .. } => match key_code {
                KeyCode::Escape => {
                    cx.request_exit();
                    true
                }
                KeyCode::Character('t') | KeyCode::Character('T') => {
                    cx.toggle_theme();
                    self.is_dark = !self.is_dark;
                    self.needs_rebuild = true;
                    cx.invalidate();
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
