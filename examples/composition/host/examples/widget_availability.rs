//! Public HAL-425A consumer. Drag each enabled surface to settle its value on
//! release. The secondary mouse press requests disable from the surface itself.
//! The ordinary host buttons request enabledness through checked widget handles.

use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{flex, widget},
        layout::{Alignment, EdgeInsets},
        widget_tree::WidgetHandle,
    },
    prelude::{Button, Flex, Label},
};
use halcyon_composition_components::availability_drag::AvailabilityDrag;
use std::{cell::RefCell, rc::Rc};

struct AvailabilityScreen {
    drags:    Option<(WidgetHandle<AvailabilityDrag>, WidgetHandle<AvailabilityDrag>)>,
    requests: Rc<RefCell<Vec<(usize, bool)>>>,
}

impl Screen for AvailabilityScreen {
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
                        widget(Label::new("Drag to adjust; release to settle. Right-click disables.")),
                        widget(AvailabilityDrag::new(20.0, true)).capture(),
                        flex(Flex::row().with_spacing(8.0), (request_button("Enable first", 0, true), request_button("Disable first", 0, false))),
                        widget(AvailabilityDrag::new(60.0, false)).capture(),
                        flex(Flex::row().with_spacing(8.0), (request_button("Enable second", 1, true), request_button("Disable second", 1, false))),
                    ),
                )
                .capture(),
            )
            .expect("mount independent drag controls");
        self.drags = Some((first, second));
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let (Some(tree), Some((first, second))) = (cx.tree.as_deref_mut(), self.drags.as_ref()) else {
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
    App::new(AppConfig::new("Independent widget availability").with_size(490.0, 340.0)).run(AvailabilityScreen {
        drags:    None,
        requests: Rc::new(RefCell::new(Vec::new())),
    });
}
