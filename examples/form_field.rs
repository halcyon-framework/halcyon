//! A retained title input with application-owned submission and field feedback.
//! Run with `cargo run --locked --example form_field`.

use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{FormFieldFeedback, flex, form_field, widget},
        layout::{Alignment, EdgeInsets, FlexParams},
        widget_tree::WidgetTree,
    },
    model::form_binder::{FormBinder, ValueSlot},
    prelude::{Button, Flex, TextField},
};
use std::{cell::Cell, rc::Rc};

fn main() {
    App::new(AppConfig::new("Halcyon - Form Field").with_size(520.0, 320.0)).run(TitleScreen {
        rebuild: true,
        title:   String::new(),
        error:   String::new(),
        form:    None,
    });
}

struct TitleForm {
    binder:   FormBinder,
    value:    ValueSlot<String>,
    submit:   Rc<Cell<bool>>,
    feedback: FormFieldFeedback,
}

struct TitleScreen {
    rebuild: bool,
    title:   String,
    error:   String,
    form:    Option<TitleForm>,
}

impl Screen for TitleScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let binder = FormBinder::new();
        let value: ValueSlot<String> = binder.slot();
        let writer = value.writer();
        let mut input = TextField::new().with_text(&self.title);
        input.set_on_change(move |text| writer.set(text.to_owned()));
        let submit = Rc::new(Cell::new(false));
        let request = submit.clone();
        let (((), feedback), ()) = cx
            .mount(flex(
                Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(12.0),
                (
                    form_field("Title", widget(input))
                        .with_help("Use at least three characters.")
                        .with_spacing(4.0)
                        .with_align_items(Alignment::Stretch)
                        .with_feedback(&self.error),
                    widget(Button::with_text("Save").on_click(move || request.set(true))).with_flex(FlexParams::fixed(42.0)),
                ),
            ))
            .expect("title form composition");
        self.form = Some(TitleForm {
            binder,
            value,
            submit,
            feedback,
        });
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(form) = &mut self.form else { return };
        let mut title = None;
        form.binder.bind(cx, |values| title = values.take(&form.value).expect("current title slot"));
        if let Some(title) = title {
            self.title = title;
        }
        if form.submit.replace(false) {
            // The button requests submission; the application decides its result.
            if self.title.trim().chars().count() < 3 {
                self.error = "Enter at least three characters.".into();
            } else {
                self.error.clear();
            }
        }
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        if let Some(form) = &self.form {
            form.feedback.set_error(tree, self.error.as_str()).expect("current title feedback");
        }
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}
