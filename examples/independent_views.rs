//! An ordinary Screen with two independently mounted views.
//! Run with `cargo run --locked --example independent_views`.

use halcyon::{
    core::composition::{ViewNotifier, flex},
    prelude::*,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const TOTAL: u32 = 4;

fn main() {
    App::new(AppConfig::new("Halcyon - Independent Views").with_size(440.0, 340.0)).run(IndependentViews::new());
}

struct Publisher {
    reading:  Rc<Cell<u32>>,
    receiver: Rc<RefCell<Option<ViewNotifier>>>,
    failure:  Option<&'static str>,
}

impl Publisher {
    fn advance(&mut self) {
        self.reading.set((self.reading.get() + 1).min(TOTAL));

        // Publish the current reading to the application's UI-local owner
        // before explicitly requesting work from the other view.
        let receiver = self.receiver.borrow().clone();
        self.failure = match receiver {
            Some(receiver) if receiver.refresh().is_ok() => None,
            _ => Some("Readout refresh unavailable"),
        };
    }

    fn text(&self) -> String {
        let reading = self.reading.get();
        match self.failure {
            Some(message) => format!("Published: {reading} — {message}"),
            None => format!("Published: {reading}"),
        }
    }
}

struct Readout {
    reading:        Rc<Cell<u32>>,
    show_remaining: bool,
}

impl Readout {
    fn detail(&self) -> String {
        if self.show_remaining {
            format!("Remaining: {}", TOTAL - self.reading.get())
        } else {
            format!("Completed: {}", self.reading.get())
        }
    }

    fn toggle(&mut self) {
        self.show_remaining = !self.show_remaining;
    }
}

pub(crate) struct IndependentViews {
    publisher: View<Publisher>,
    readout:   View<Readout>,
}

impl IndependentViews {
    pub(crate) fn new() -> Self {
        let reading = Rc::new(Cell::new(0));
        let receiver = Rc::new(RefCell::new(None));
        let readout = View::new(
            Readout {
                reading:        reading.clone(),
                show_remaining: false,
            },
            |view| {
                view.layout(Flex::column().with_spacing(8.0));
                view.button("Toggle details").on_click(Readout::toggle);
                view.label(Readout::detail);
                view.label(|model| format!("Steps: {} / {TOTAL}", model.reading.get()));
                view.progress(|model| model.reading.get() as f32 / TOTAL as f32);
            },
        )
        .on_mount({
            let receiver = receiver.clone();

            move |notifier| *receiver.borrow_mut() = Some(notifier)
        });

        let publisher = View::new(
            Publisher {
                reading,
                receiver,
                failure: None,
            },
            |view| {
                view.layout(Flex::column().with_spacing(8.0));
                view.button("Advance reading").on_click(Publisher::advance);
                view.label(Publisher::text);
            },
        )
        .on_command_failure(|model, _report| model.failure = Some("Publisher command unavailable"));

        Self { publisher, readout }
    }
}

impl Screen for IndependentViews {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let (root, ()) = cx
            .mount(flex(Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(18.0), ()).capture())
            .expect("independent views root");
        self.publisher.mount_under(cx, &root).expect("publisher view");
        self.readout.mount_under(cx, &root).expect("readout view");
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.publisher.flush_pending_actions(cx);
        self.readout.flush_pending_actions(cx);
    }
}
