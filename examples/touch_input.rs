//! Tap the controls to edit or select. Drag from the same controls to scroll.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::{EdgeInsets, FlexParams};
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::{NodeId, WidgetTree};
use halcyon::prelude::{Button, Flex, Label, ScrollArea, TextField};
use halcyon::widgets::{
    checkbox::Checkbox, combo_box::ComboBox, slider::Slider, spin_box::SpinBox, switch::Switch,
    text_area::TextArea,
};
use std::cell::Cell;
use std::rc::Rc;

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn main() {
    run_touch_input();
}

pub(crate) fn run_touch_input() {
    App::new(AppConfig::new("Touch Input").with_size(390.0, 640.0)).run(TouchInput {
        placeholder: Label::new(""),
        rebuild: true,
        tap_count: Rc::new(Cell::new(0)),
        tap_status: None,
        displayed_taps: 0,
    });
}

struct TouchInput {
    placeholder: Label,
    rebuild: bool,
    tap_count: Rc<Cell<u64>>,
    tap_status: Option<NodeId>,
    displayed_taps: u64,
}

impl Screen for TouchInput {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let scroll = cx.mount_child(Box::new(ScrollArea::new_unwired()));
        let body = cx.tree.add_child(
            scroll,
            Box::new(
                Flex::column()
                    .with_padding(EdgeInsets::all(20.0))
                    .with_spacing(12.0),
            ),
            None,
            0,
        );
        cx.tree
            .node_mut(scroll)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body);

        let mut options = ComboBox::simple((1..=24).map(|i| format!("Option {i}")).collect());
        options.set_text_input_enabled(false);
        let tap_count = Rc::clone(&self.tap_count);
        let tap_button = Button::with_text("Test tap").on_click(move || {
            let next = tap_count.get().checked_add(1).expect("tap count overflow");
            tap_count.set(next);
        });
        let controls: [(Box<dyn Widget>, f32); 16] = [
            (Box::new(Label::new("Touch Input").with_size(25.0)), 34.0),
            (
                Box::new(Label::new("Tap to edit or choose. Swipe to scroll.")),
                26.0,
            ),
            (Box::new(Label::new("Email")), 23.0),
            (
                Box::new(TextField::new().with_placeholder("name@example.com")),
                38.0,
            ),
            (Box::new(Label::new("Profile")), 23.0),
            (Box::new(options), 38.0),
            (
                Box::new(Checkbox::new().with_label("Send me updates")),
                35.0,
            ),
            (Box::new(Label::new("Notes")), 23.0),
            (
                Box::new(TextArea::new().with_placeholder("Try Enter, emoji, or IME")),
                116.0,
            ),
            (Box::new(Label::new("Volume")), 23.0),
            (Box::new(Slider::new(0.0, 100.0).with_value(30.0)), 37.0),
            (Box::new(Label::new("Quantity")), 23.0),
            (Box::new(SpinBox::new().with_value(5)), 38.0),
            (
                Box::new(Switch::new().with_label("Include notifications")),
                36.0,
            ),
            (
                Box::new(Label::new("Scroll to either end. Touch to stop a flick.")),
                26.0,
            ),
            (Box::new(tap_button), 42.0),
        ];
        for (widget, height) in controls {
            let child = cx.tree.add_child(body, widget, None, 0);
            cx.tree.set_flex(child, FlexParams::fixed(height));
        }
        self.displayed_taps = self.tap_count.get();
        let status = cx.tree.add_child(
            body,
            Box::new(Label::new(format!("Test tap count: {}", self.displayed_taps))),
            None,
            0,
        );
        cx.tree.set_flex(status, FlexParams::fixed(23.0));
        self.tap_status = Some(status);
        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        let count = self.tap_count.get();
        if count == self.displayed_taps {
            return;
        }
        let Some(status) = self.tap_status else {
            return;
        };
        tree.node_mut(status)
            .expect("current tap status mount")
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<Label>()
            .expect("tap status Label")
            .set_text(format!("Test tap count: {count}"));
        tree.mark_layout_dirty(status);
        self.displayed_taps = count;
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}
