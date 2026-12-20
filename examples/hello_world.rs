//! A small example of a native screen and a button that updates a counter.
//! Run with `cargo run --example hello_world`.

use halcyon::{
    core::composition::{build, flex, widget},
    prelude::*,
};
use std::{cell::Cell, rc::Rc};

fn main() {
    let config = AppConfig::new("Halcyon - Hello World").with_size(440.0, 260.0);
    App::new(config).run(HelloWorld {
        clicks:         0,
        pending_clicks: Rc::new(Cell::new(0)),
        status:         None,
    });
}

struct HelloWorld {
    clicks:         u64,
    pending_clicks: Rc<Cell<u64>>,
    status:         Option<WidgetHandle<Label>>,
}

impl Screen for HelloWorld {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let pending_clicks = Rc::clone(&self.pending_clicks);
        let button = Button::with_text("Click me").on_click(move || {
            pending_clicks.set(pending_clicks.get().checked_add(1).expect("pending click count overflow"));
        });
        self.status = Some(
            cx.mount(flex(
                Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(12.0),
                build(|scope| {
                    scope.mount(widget(Label::new("Hello, world!")))?;
                    scope.mount(widget(button))?;
                    scope.mount(widget(Label::new(format!("Clicks: {}", self.clicks))).capture())
                }),
            ))
            .expect("Hello World composition"),
        );
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let pending = self.pending_clicks.replace(0);
        if pending == 0 {
            return;
        }
        self.clicks = self.clicks.checked_add(pending).expect("click count overflow");
        let status = self.status.as_ref().expect("mounted HelloWorld status");
        let tree = cx.tree.as_deref_mut().expect("HelloWorld post-route tree");
        tree.set_label_text(status, format!("Clicks: {}", self.clicks))
            .expect("current HelloWorld status mount");
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}
