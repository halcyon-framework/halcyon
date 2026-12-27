//! A retained title input with application-owned submission and field feedback.
//! Run with `cargo run --locked --example form_field`.

use halcyon::{
    core::{
        app::{Screen, ScreenContext, ScreenFrameContext},
        composition::{FormFieldFeedback, flex, form_field, widget},
        layout::{Alignment, EdgeInsets, FlexParams},
    },
    model::{
        form_binder::{FormBinder, ValueSlot},
        local_commands::{LocalCommandProjection, LocalCommandSettleError, LocalCommands},
    },
    prelude::{Button, Flex, TextField},
};

const MIN_TITLE_CHARS: usize = 3;

#[cfg(not(test))]
fn main() {
    use halcyon::core::app::{App, AppConfig};

    App::new(AppConfig::new("Halcyon - Form Field").with_size(520.0, 320.0)).run(TitleScreen::new());
}

#[derive(Default)]
struct TitleDraft {
    text:    String,
    message: String,
}

impl TitleDraft {
    fn validate(&mut self, (): ()) {
        if self.text.trim().chars().count() < MIN_TITLE_CHARS {
            self.message = format!("Enter at least {MIN_TITLE_CHARS} characters.");
        } else {
            self.message.clear();
        }
    }
}

struct TitleForm {
    binder:   FormBinder,
    value:    ValueSlot<String>,
    feedback: FormFieldFeedback,
}

pub(crate) struct TitleScreen {
    rebuild:  bool,
    draft:    TitleDraft,
    commands: LocalCommands<()>,
    form:     Option<TitleForm>,
}

impl TitleScreen {
    pub(crate) fn new() -> Self {
        Self {
            rebuild:  true,
            draft:    TitleDraft::default(),
            commands: LocalCommands::new(),
            form:     None,
        }
    }
}

impl Screen for TitleScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let binder = FormBinder::new();
        let value: ValueSlot<String> = binder.slot();
        let writer = value.writer();
        let mut input = TextField::new().with_text(&self.draft.text);
        input.set_on_change(move |text| writer.set(text.to_owned()));
        let emitter = cx.bind_local_commands(&mut self.commands).expect("title form command owner");
        let (((), feedback), ()) = cx
            .mount(flex(
                Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(12.0),
                (
                    form_field("Title", widget(input))
                        .with_help(format!("Use at least {MIN_TITLE_CHARS} characters."))
                        .with_spacing(4.0)
                        .with_align_items(Alignment::Stretch)
                        .with_feedback(&self.draft.message),
                    widget(Button::with_text("Save").on_click(emitter.callback(()))).with_flex(FlexParams::fixed(42.0)),
                ),
            ))
            .expect("title form composition");
        self.form = Some(TitleForm { binder, value, feedback });
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(form) = &mut self.form else {
            return;
        };

        form.binder.bind(cx, |values| {
            if let Some(title) = values.take(&form.value).expect("current title slot") {
                self.draft.text = title;
            }
        });

        let project = |draft: &mut TitleDraft, cx: &mut ScreenContext<'_>| {
            LocalCommandProjection::checked(
                cx,
                |tree| form.feedback.set_error(tree, draft.message.as_str()),
                |error| eprintln!("Form Field feedback refused: {error}"),
            )
        };
        let result = self.commands.settle_with(cx, &mut self.draft, TitleDraft::validate, project);

        match result {
            Ok(done) if done.report.has_failures() => eprintln!("Form Field command failures: {:?}", done.report),
            // Pending, blocked or retired work needs no extra write here.
            Ok(_) | Err(LocalCommandSettleError::Suspended) => {}
            Err(error) => eprintln!("Form Field Save settlement refused: {error}"),
        }
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_counts_trimmed_unicode_scalars_and_preserves_title_bytes() {
        let too_short = format!("  {}  ", "é".repeat(MIN_TITLE_CHARS - 1));
        let accepted = format!("  e\u{301}{}  ", "é".repeat(MIN_TITLE_CHARS - 2));
        let diagnostic = format!("Enter at least {MIN_TITLE_CHARS} characters.");
        let mut draft = TitleDraft::default();

        for _ in 0..2 {
            draft.text.clone_from(&too_short);
            draft.validate(());
            assert_eq!(draft.text, too_short);
            assert_eq!(draft.message, diagnostic);

            draft.text.clone_from(&accepted);
            assert_eq!(draft.message, diagnostic);
            draft.validate(());
            assert_eq!(draft.text, accepted);
            assert!(draft.message.is_empty());
        }
    }

    #[test]
    fn screen_initial_rebuild_is_consumed_and_validation_leaves_the_flag_alone() {
        let mut screen = TitleScreen::new();
        assert!(screen.take_rebuild_flag());
        screen.draft.validate(());
        assert!(!screen.take_rebuild_flag());

        screen.mark_rebuild();
        screen.draft.validate(());
        assert!(screen.take_rebuild_flag());
        assert!(!screen.take_rebuild_flag());
    }
}
