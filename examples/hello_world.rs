//! A retained counter declared with View.
//! Run with `cargo run --locked --example hello_world`.
//! Continue with `command_order`, then `local_commands` for an editor.

use halcyon::prelude::*;

fn main() {
    App::new(AppConfig::new("Halcyon - Hello World").with_size(440.0, 260.0)).run(counter_view(Counter::default()));
}

#[derive(Default)]
struct Counter {
    clicks:  u64,
    failure: Option<&'static str>,
}

impl Counter {
    fn increment(&mut self) {
        match self.clicks.checked_add(1) {
            Some(next) => self.clicks = next,
            None => self.failure = Some("Count limit reached"),
        }
    }

    fn text(&self) -> String {
        match self.failure {
            Some(message) => format!("Clicks: {} — {message}", self.clicks),
            None => format!("Clicks: {}", self.clicks),
        }
    }
}

fn counter_view(counter: Counter) -> View<Counter> {
    View::new(counter, |view| {
        view.layout(Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(12.0));
        view.text("Hello, world!");
        view.button("Click me").on_click(Counter::increment);
        view.label(Counter::text);
    })
    .on_command_failure(|counter, _report| counter.failure = Some("Counter reported an error"))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn screen(clicks: u64) -> impl Screen {
        counter_view(Counter { clicks, ..Default::default() })
    }

    pub(crate) fn screen_with_refresh(publish: impl Fn(halcyon::core::composition::ViewNotifier) + 'static) -> impl Screen {
        counter_view(Counter::default()).on_mount(publish)
    }

    #[test]
    fn ordinary_counter_state_keeps_every_increment() {
        let mut counter = Counter::default();
        counter.increment();
        counter.increment();
        assert_eq!(counter.text(), "Clicks: 2");
    }

    #[test]
    fn checked_overflow_is_visible_and_never_wraps() {
        let mut counter = Counter {
            clicks: u64::MAX,
            ..Default::default()
        };
        counter.increment();
        counter.increment();
        assert_eq!(counter.clicks, u64::MAX);
        assert_eq!(counter.text(), format!("Clicks: {} — Count limit reached", u64::MAX));
    }
}
