//! A native screen with one local command and a retained counter.
//! Run with `cargo run --locked --example hello_world`.
//! Continue with `command_order`, then `local_commands` for an editor.

use halcyon::{
    core::composition::{build, flex, widget},
    prelude::*,
};

fn main() {
    App::new(AppConfig::new("Halcyon - Hello World").with_size(440.0, 260.0)).run(HelloWorld::default());
}

#[derive(Default)]
struct Counter {
    clicks:  u64,
    failure: Option<&'static str>,
}

impl Counter {
    fn increment(&mut self, (): ()) {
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

    fn project(&self, cx: &mut ScreenContext<'_>, status: &WidgetHandle<Label>) -> LocalCommandProjection {
        let Some(tree) = cx.tree.as_deref_mut() else {
            return LocalCommandProjection::Refused;
        };

        match tree.set_label_text(status, self.text()) {
            Ok(_) => LocalCommandProjection::Complete,
            Err(error) => {
                eprintln!("Hello World projection refused: {error}");

                LocalCommandProjection::Refused
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct HelloWorld {
    counter:  Counter,
    commands: LocalCommands<()>,
    status:   Option<WidgetHandle<Label>>,
}

impl Screen for HelloWorld {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let increment = cx.bind_local_commands(&mut self.commands).expect("Hello World construction owner");
        let button = Button::with_text("Click me").on_click(increment.callback(()));

        self.status = Some(
            cx.mount(flex(
                Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(12.0),
                build(|scope| {
                    scope.mount(widget(Label::new("Hello, world!")))?;
                    scope.mount(widget(button))?;
                    scope.mount(widget(Label::new(self.counter.text())).capture())
                }),
            ))
            .expect("Hello World composition"),
        );
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(status) = self.status.as_ref() else {
            return;
        };

        // Recovery projects the current counter without incrementing it again.
        let result = self
            .commands
            .settle_with(cx, &mut self.counter, Counter::increment, |counter, cx| counter.project(cx, status));

        match result {
            Ok(settlement) if !settlement.report.has_failures() => return,
            Ok(settlement) => {
                self.counter.failure = Some("Counter reported an error");

                if matches!(settlement.state, LocalCommandSettlementState::ProjectionRefused | LocalCommandSettlementState::Retired) {
                    return;
                }
            }
            Err(LocalCommandSettleError::Suspended) => return,
            Err(error) => {
                self.counter.failure = Some("Counter unavailable");
                eprintln!("Hello World settlement refused: {error}");
            }
        }

        if self.counter.project(cx, status) == LocalCommandProjection::Refused {
            eprintln!("Hello World failure presentation unavailable");
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn screen(clicks: u64) -> HelloWorld {
        HelloWorld {
            counter: Counter { clicks, ..Default::default() },
            ..Default::default()
        }
    }

    #[test]
    fn ordinary_counter_state_keeps_every_increment() {
        let mut counter = Counter::default();
        counter.increment(());
        counter.increment(());
        assert_eq!(counter.text(), "Clicks: 2");
    }

    #[test]
    fn checked_overflow_is_visible_and_never_wraps() {
        let mut counter = screen(u64::MAX).counter;
        counter.increment(());
        counter.increment(());
        assert_eq!(counter.clicks, u64::MAX);
        assert_eq!(counter.text(), format!("Clicks: {} — Count limit reached", u64::MAX));
    }
}
