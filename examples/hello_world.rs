//! A small example of a native screen and a button that updates a counter.
//! Run with `cargo run --example hello_world`.

use halcyon::{
    core::composition::{build, flex, widget},
    prelude::*,
};

fn main() {
    let config = AppConfig::new("Halcyon - Hello World").with_size(440.0, 260.0);

    App::new(config).run(HelloWorld {
        clicks:   0,
        commands: LocalCommands::new(),
        status:   None,
        failure:  None,
    });
}

struct HelloWorld {
    clicks:   u64,
    commands: LocalCommands<()>,
    status:   Option<WidgetHandle<Label>>,
    failure:  Option<&'static str>,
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

                    scope.mount(widget(Label::new(format!("Clicks: {}", self.clicks))).capture())
                }),
            ))
            .expect("Hello World composition"),
        );
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        if self.status.is_none() {
            return;
        }

        let Self {
            commands,
            clicks,
            status,
            failure,
        } = self;

        let result = commands.settle(cx, |work, cx| {
            if let LocalCommandWork::Command(()) = work {
                match clicks.checked_add(1) {
                    Some(next) => *clicks = next,
                    None => *failure = Some("Count limit reached"),
                }
            }

            let text = failure.map_or_else(|| format!("Clicks: {clicks}"), |message| format!("Clicks: {clicks} — {message}"));

            let Some((tree, status)) = cx.tree.as_deref_mut().zip(status.as_ref()) else {
                return LocalCommandProjection::Refused;
            };

            match tree.set_label_text(status, text) {
                Ok(_) => LocalCommandProjection::Complete,
                Err(error) => {
                    eprintln!("Hello World projection refused: {error}");

                    LocalCommandProjection::Refused
                }
            }
        });

        match result {
            Err(LocalCommandSettleError::Suspended) => return,
            Ok(settlement) => {
                if settlement.report.has_failures() {
                    *failure = Some("Counter reported an error");
                }

                if settlement.state == LocalCommandSettlementState::ProjectionRefused {
                    return;
                }
            }
            Err(error) => {
                *failure = Some("Counter unavailable");
                eprintln!("Hello World settlement refused: {error}");
            }
        }

        if let Some(message) = *failure {
            let Some((tree, status)) = cx.tree.as_deref_mut().zip(status.as_ref()) else {
                return;
            };

            if let Err(error) = tree.set_label_text(status, format!("Clicks: {clicks} — {message}")) {
                eprintln!("Hello World failure presentation refused: {error}");
            }
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}
