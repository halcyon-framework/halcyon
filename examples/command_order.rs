//! Add1 then Double gives a different result from Double then Add1.
//! Run with `cargo run --locked --example command_order`.

use halcyon::{
    core::composition::{build, flex, widget},
    prelude::*,
};

fn main() {
    App::new(AppConfig::new("Halcyon - Command Order").with_size(440.0, 300.0)).run(CommandOrder::default());
}

#[derive(Clone, Copy)]
enum Command {
    Add1,
    Double,
    Reset,
}

#[derive(Default)]
struct Count {
    value:   u64,
    failure: Option<&'static str>,
}

impl Count {
    fn apply(&mut self, command: Command) {
        let next = match command {
            Command::Add1 => self.value.checked_add(1),
            Command::Double => self.value.checked_mul(2),
            Command::Reset => {
                self.failure = None;

                Some(0)
            }
        };

        match next {
            Some(value) => self.value = value,
            None => self.failure = Some("Count limit reached"),
        }
    }

    fn text(&self) -> String {
        match self.failure {
            Some(message) => format!("Count: {} — {message}", self.value),
            None => format!("Count: {}", self.value),
        }
    }

    fn project(&self, cx: &mut ScreenContext<'_>, output: &WidgetHandle<Label>) -> LocalCommandProjection {
        let Some(tree) = cx.tree.as_deref_mut() else {
            return LocalCommandProjection::Refused;
        };

        match tree.set_label_text(output, self.text()) {
            Ok(_) => LocalCommandProjection::Complete,
            Err(error) => {
                eprintln!("Command Order projection refused: {error}");

                LocalCommandProjection::Refused
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct CommandOrder {
    count:    Count,
    commands: LocalCommands<Command>,
    output:   Option<WidgetHandle<Label>>,
}

impl Screen for CommandOrder {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let emitter = cx.bind_local_commands(&mut self.commands).expect("command-order construction owner");

        self.output = Some(
            cx.mount(flex(
                Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(12.0),
                build(|scope| {
                    scope.mount(widget(Button::with_text("Add1").on_click(emitter.callback(Command::Add1))))?;
                    scope.mount(widget(Button::with_text("Double").on_click(emitter.callback(Command::Double))))?;
                    scope.mount(widget(Button::with_text("Reset").on_click(emitter.callback(Command::Reset))))?;
                    scope.mount(widget(Label::new(self.count.text())).capture())
                }),
            ))
            .expect("command-order composition"),
        );
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(output) = self.output.as_ref() else {
            return;
        };

        let result = self
            .commands
            .settle_with(cx, &mut self.count, Count::apply, |count, cx| count.project(cx, output));

        match result {
            Ok(settlement) if !settlement.report.has_failures() => return,
            Ok(settlement) => {
                self.count.failure = Some("Commands reported an error");

                if matches!(settlement.state, LocalCommandSettlementState::ProjectionRefused | LocalCommandSettlementState::Retired) {
                    return;
                }
            }
            Err(LocalCommandSettleError::Suspended) => return,
            Err(error) => {
                self.count.failure = Some("Commands unavailable");
                eprintln!("Command Order settlement refused: {error}");
            }
        }

        if self.count.project(cx, output) == LocalCommandProjection::Refused {
            eprintln!("Command Order failure presentation unavailable");
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn screen(value: u64) -> CommandOrder {
        CommandOrder {
            count: Count { value, ..Default::default() },
            ..Default::default()
        }
    }

    #[test]
    fn command_order_is_observable() {
        let mut count = Count::default();

        for command in [Command::Reset, Command::Add1, Command::Double] {
            count.apply(command);
        }

        assert_eq!(count.text(), "Count: 2");

        for command in [Command::Reset, Command::Double, Command::Add1] {
            count.apply(command);
        }

        assert_eq!(count.text(), "Count: 1");
    }

    #[test]
    fn checked_arithmetic_and_reset_have_visible_outcomes() {
        let mut count = screen(u64::MAX).count;
        count.apply(Command::Add1);
        assert_eq!(count.value, u64::MAX);
        assert_eq!(count.failure, Some("Count limit reached"));

        count.apply(Command::Reset);
        assert_eq!(count.text(), "Count: 0");

        count.value = u64::MAX;
        count.apply(Command::Double);
        assert_eq!(count.value, u64::MAX);
        assert_eq!(count.failure, Some("Count limit reached"));

        count.apply(Command::Reset);
        assert_eq!(count.text(), "Count: 0");
    }
}
