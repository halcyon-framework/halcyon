//! An editable View: owned draft, explicit submission and application validation.
//!
//! Run with `cargo run --locked --example view_form`. Type a message and use
//! Submit or captured Enter. Clear changes only the draft; blank submission
//! reports a domain refusal and preserves the last accepted message.

use halcyon::prelude::*;

#[derive(Default)]
struct Message {
    draft:  String,
    sent:   String,
    status: &'static str,
}

impl Message {
    fn submit(&mut self) {
        if self.draft.trim().is_empty() {
            self.status = "Enter a message before submitting";
            return;
        }

        self.sent.clone_from(&self.draft);
        self.status = "Message submitted";
    }
}

fn message_view() -> View<Message> {
    View::form(Message::default(), |view| {
        view.layout(Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(8.0));
        view.text("Message");
        view.text_field(|m| &m.draft, |m, text| m.draft = text).on_submit(Message::submit);
        view.button("Submit").on_click(Message::submit);
        view.button("Clear").on_click(|m| m.draft.clear());
        view.label(|m| format!("Draft: {}", m.draft));
        view.label(|m| format!("Submitted: {}", m.sent));
        view.label(|m| m.status);
    })
    .on_command_failure(|m, _| m.status = "Message command unavailable; check the diagnostic")
}

fn main() {
    App::new(AppConfig::new("Message").with_size(440.0, 360.0)).run(message_view());
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn screen() -> impl Screen {
        message_view()
    }

    #[test]
    fn view_form_rejects_blank_and_keeps_last_accepted_message() {
        let mut message = Message {
            draft: "hello".into(),
            ..Message::default()
        };
        message.submit();
        message.draft.clear();
        message.submit();
        assert_eq!(message.sent, "hello");
        assert_eq!(message.status, "Enter a message before submitting");
    }

    #[test]
    fn view_form_accepts_repaired_draft_without_a_model_clone() {
        let mut message = Message::default();
        message.submit();
        message.draft = "β repaired".into();
        message.submit();
        assert_eq!(message.sent, "β repaired");
        assert_eq!(message.status, "Message submitted");
    }
}
