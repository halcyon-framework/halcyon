//! Small application-owned annotations; live controls keep their normal input owners.

use super::{model::Model, ui::Ui};
use halcyon::{
    core::widget_tree::WidgetHandle,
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
/// Returns its retained extent for changed-only metric updates. Mount in a row;
/// its flex basis describes the bracket width.
pub(super) fn dimension(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    parent: halcyon::core::widget_tree::NodeId,
    span: f32,
    breadth: f32,
    vertical: bool,
) -> halcyon::core::widget_tree::WidgetHandle<halcyon::widgets::container::Container> {
    use halcyon::{
        core::{
            composition::{flex, mount, underlay, widget},
            layout::{Alignment, Justification},
        },
        widgets::{divider::Divider, flex::Flex},
    };
    let (width, height) = if vertical { (breadth, span) } else { (span, breadth) };
    let host = super::compose::put(
        tree,
        parent,
        halcyon::widgets::container::Container::empty().with_width(width).with_height(height),
        halcyon::core::layout::FlexParams::fixed(width),
    );
    let parent = tree.resolve_widget(&host).expect("measurement extent");
    if vertical {
        mount(
            tree,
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
            tree,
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
    host
}
