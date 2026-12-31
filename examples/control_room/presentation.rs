//! Small application-owned annotations; live controls keep their normal input owners.

use super::{model::Model, ui::Ui};
use halcyon::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetHandle},
    },
    utils::id::WidgetInternalId,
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

/// The dimensions are the actual local line segments, rather than a spacing string.
pub(super) struct Dimension {
    id:       WidgetInternalId,
    vertical: bool,
}

impl Dimension {
    pub fn new(vertical: bool) -> Self {
        Self {
            id: WidgetInternalId::new(),
            vertical,
        }
    }
}

impl WidgetDowncast for Dimension {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Dimension {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, _: &mut LayoutContext, c: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(c.constrain(Size::new(1.0, 1.0)))
    }

    fn paint(&self, cx: &mut PaintContext, r: RectF, _: &[NodeId]) {
        let ink = cx.theme.colors.typography.secondary;
        let segments = if self.vertical {
            [
                RectF::new(r.center().x, r.y, 1.0, r.height),
                RectF::new(r.x, r.y, r.width, 1.0),
                RectF::new(r.x, r.bottom() - 1.0, r.width, 1.0),
            ]
        } else {
            [
                RectF::new(r.x, r.center().y, r.width, 1.0),
                RectF::new(r.x, r.y, 1.0, r.height),
                RectF::new(r.right() - 1.0, r.y, 1.0, r.height),
            ]
        };
        for segment in segments {
            cx.scene.push_rect(segment, ink, 3, None);
        }
    }
}
