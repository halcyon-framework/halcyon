//! A View whose Add1 and Double operations make delivery order visible.
//! Run with `cargo run --locked --example command_order`.

use halcyon::prelude::*;

fn main() {
    App::new(AppConfig::new("Halcyon - Command Order").with_size(440.0, 300.0)).run(command_view(Count::default()));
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
}

fn command_view(count: Count) -> View<Count> {
    View::new(count, |view| {
        view.layout(Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(12.0));
        view.button("Add1").on_click(|count| count.apply(Command::Add1));
        view.button("Double").on_click(|count| count.apply(Command::Double));
        view.button("Reset").on_click(|count| count.apply(Command::Reset));
        view.label(Count::text);
    })
    .on_command_failure(|count, _report| count.failure = Some("Commands reported an error"))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn screen(value: u64) -> impl Screen {
        command_view(Count { value, ..Default::default() })
    }

    pub(crate) fn screen_with_refresh(publish: impl Fn(halcyon::core::composition::ViewNotifier) + 'static) -> impl Screen {
        command_view(Count::default()).on_mount(publish)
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
        let mut count = Count {
            value: u64::MAX,
            ..Default::default()
        };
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
