//! Small application-owned annotations; live controls keep their normal input owners.

use super::{model::Model, ui::Ui};
use halcyon::{
    core::{math::RectF, widget_tree::WidgetHandle},
    widgets::{label::Label, text_field::TextField},
};

#[derive(Clone, Copy)]
pub(super) enum Tone {
    Error,
    Warning,
    Healthy,
    Pending,
}

impl Tone {
    fn feedback_role(self) -> halcyon::core::theme::FeedbackTextRole {
        use halcyon::core::theme::FeedbackTextRole;
        match self {
            Self::Error => FeedbackTextRole::Error,
            Self::Warning => FeedbackTextRole::Warning,
            Self::Healthy => FeedbackTextRole::Success,
            Self::Pending => FeedbackTextRole::Pending,
        }
    }
}

pub(super) fn field_tone(ui: &mut Ui, handle: WidgetHandle<TextField>, tone: impl Fn(&Model) -> Option<Tone> + 'static) {
    ui.projections.push(Box::new(move |tree, model| {
        let tone = tone(model);
        let validation = match tone {
            Some(Tone::Error) => halcyon::core::theme::ControlValidationState::Error,
            Some(Tone::Warning) => halcyon::core::theme::ControlValidationState::Warning,
            Some(Tone::Healthy) => halcyon::core::theme::ControlValidationState::Success,
            _ => halcyon::core::theme::ControlValidationState::Neutral,
        };
        tree.update_widget(&handle, |field, effects| {
            if field.set_feedback(validation, matches!(tone, Some(Tone::Pending))) {
                effects.invalidate_paint();
            }
        })
        .expect("retained validation field appearance");
    }));
}

pub(super) fn line_tone(ui: &mut Ui, handle: WidgetHandle<Label>, tone: impl Fn(&Model) -> Tone + 'static) {
    ui.projections.push(Box::new(move |tree, model| {
        tree.update_widget(&handle, |label, effects| {
            if label.set_feedback_ink(Some(tone(model).feedback_role())) {
                effects.invalidate_paint();
            }
        })
        .expect("retained semantic Label");
    }));
}

/// A bracket made from three ordinary Dividers at the actual offered span.
pub(super) fn dimension(grid: &mut super::layout::GridBuilder<'_>, bounds: RectF, vertical: bool) {
    use halcyon::{
        core::{
            composition::{flex, mount, underlay, widget},
            layout::{Alignment, Justification},
        },
        widgets::{divider::Divider, flex::Flex},
    };
    let parent = grid.reserve(bounds, super::layout::Fit::Rigid);
    if vertical {
        mount(
            grid.tree,
            parent,
            underlay(
                flex(Flex::row().with_justify_content(Justification::Center).with_align_items(Alignment::Stretch), (widget(Divider::vertical()),)),
                flex(
                    Flex::column()
                        .with_justify_content(Justification::SpaceBetween)
                        .with_align_items(Alignment::Stretch),
                    (widget(Divider::horizontal()), widget(Divider::horizontal())),
                ),
            ),
        )
        .expect("ordinary vertical measurement");
    } else {
        mount(
            grid.tree,
            parent,
            underlay(
                flex(Flex::column().with_justify_content(Justification::Center).with_align_items(Alignment::Stretch), (widget(Divider::horizontal()),)),
                flex(
                    Flex::row()
                        .with_justify_content(Justification::SpaceBetween)
                        .with_align_items(Alignment::Stretch),
                    (widget(Divider::vertical()), widget(Divider::vertical())),
                ),
            ),
        )
        .expect("ordinary horizontal measurement");
    }
}
