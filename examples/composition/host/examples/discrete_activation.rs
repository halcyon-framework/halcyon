//! An ordinary App using an independent HAL-425B discrete control.

use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{flex, widget},
        layout::{Alignment, EdgeInsets},
        widget_tree::WidgetHandle,
    },
    prelude::{Button, Flex, Label},
};
use halcyon_composition_components::discrete_activation::ActivationCounter;
use std::{cell::RefCell, rc::Rc};

struct CounterScreen {
    counters: Option<(WidgetHandle<ActivationCounter>, WidgetHandle<ActivationCounter>)>,
    requests: Rc<RefCell<Vec<(usize, bool)>>>,
}

impl Screen for CounterScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let request_button = |caption: &str, index, enabled| {
            let requests = self.requests.clone();
            widget(Button::with_text(caption).on_click(move || requests.borrow_mut().push((index, enabled))))
        };
        let (_, (_, first, _, second, _)) = cx
            .mount(
                flex(
                    Flex::column()
                        .with_padding(EdgeInsets::all(16.0))
                        .with_spacing(12.0)
                        .with_align_items(Alignment::Stretch),
                    (
                        widget(Label::new("Release inside to count. Leaving cancels the press.")),
                        widget(ActivationCounter::new(0, true)).capture(),
                        flex(Flex::row().with_spacing(8.0), (request_button("Enable first", 0, true), request_button("Disable first", 0, false))),
                        widget(ActivationCounter::new(10, false)).capture(),
                        flex(Flex::row().with_spacing(8.0), (request_button("Enable second", 1, true), request_button("Disable second", 1, false))),
                    ),
                )
                .capture(),
            )
            .expect("mount independent activation counters");
        self.counters = Some((first, second));
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let (Some(tree), Some((first, second))) = (cx.tree.as_deref_mut(), self.counters.as_ref()) else {
            return;
        };
        for (index, enabled) in self.requests.borrow_mut().drain(..) {
            let handle = if index == 0 { first } else { second };
            if let Err(error) = tree.request_widget_enabled_handle(handle, enabled) {
                eprintln!("Availability request refused: {error}");
            }
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

fn main() {
    App::new(AppConfig::new("Independent discrete activation").with_size(490.0, 320.0)).run(CounterScreen {
        counters: None,
        requests: Rc::new(RefCell::new(Vec::new())),
    });
}
