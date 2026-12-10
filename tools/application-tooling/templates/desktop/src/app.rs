use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{flex, widget},
        event::FusedInputEvent,
        layout::EdgeInsets,
        widget_tree::{WidgetHandle, WidgetTree},
    },
    prelude::{Button, Flex, Label, TextField},
    widgets::combo_box::ComboBox,
};
use std::{cell::Cell, rc::Rc};

pub fn run() {
    App::new(AppConfig::new("Halcyon Starter").with_size(440.0, 320.0)).run(StarterScreen {
        rebuild:        true,
        tap_count:      0,
        pending_taps:   Rc::new(Cell::new(0)),
        tap_status:     None,
        displayed_taps: 0,
    });
}

struct StarterScreen {
    rebuild:        bool,
    tap_count:      u64,
    pending_taps:   Rc<Cell<u64>>,
    tap_status:     Option<WidgetHandle<Label>>,
    displayed_taps: u64,
}

impl Screen for StarterScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let mut options = ComboBox::simple(vec!["Option 1".into(), "Option 2".into(), "Option 3".into()]);
        options.set_text_input_enabled(false);

        let pending_taps = Rc::clone(&self.pending_taps);
        let tap = Button::with_text("Test tap").on_click(move || {
            pending_taps.set(pending_taps.get().checked_add(1).expect("pending tap count overflow"));
        });
        self.displayed_taps = self.tap_count;
        let ((), (), (), (), status) = cx
            .mount(flex(
                Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(12.0),
                (
                    widget(Label::new("Halcyon Starter")),
                    widget(TextField::new().with_placeholder("Type here")),
                    widget(options),
                    widget(tap),
                    widget(Label::new(format!("Test tap count: {}", self.displayed_taps))).capture(),
                ),
            ))
            .expect("Starter composition");
        self.tap_status = Some(status);
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn flush_pending_actions(&mut self, _cx: &mut ScreenContext<'_>) {
        let pending = self.pending_taps.replace(0);
        self.tap_count = self.tap_count.checked_add(pending).expect("tap count overflow");
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        let count = self.tap_count;
        if count == self.displayed_taps {
            return;
        }
        let Some(status) = self.tap_status.as_ref() else {
            return;
        };
        tree.set_label_text(status, format!("Test tap count: {count}"))
            .expect("current Starter status mount");
        self.displayed_taps = count;
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}
