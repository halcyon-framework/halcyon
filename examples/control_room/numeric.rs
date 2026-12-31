//! Ordinary retained TextFields; only owned intents cross into application settlement.

use super::{
    commands::{Actions, Command, NumericKey, NumericOrigin},
    layout::{Fit, GridBuilder},
    model::{InspectorProperty, PointId, Shared},
    ui::Ui,
};
use halcyon::{
    core::{paragraph::TextAlign, widget_tree::WidgetHandle},
    widgets::text_field::TextField,
};
use std::{cell::Cell, rc::Rc};

#[derive(Clone)]
pub(super) enum Subject {
    Inspector(Rc<Cell<Option<PointId>>>),
}

impl Subject {
    fn get(&self) -> Option<PointId> {
        match self {
            Self::Inspector(current) => current.get(),
        }
    }

    fn key(&self, property: InspectorProperty) -> Option<NumericKey> {
        self.get().map(|point| NumericKey { point, property })
    }
}

pub(super) fn mount(
    grid: &mut GridBuilder<'_>,
    bounds: halcyon::core::math::RectF,
    shared: &Shared,
    actions: &Actions,
    ui: &mut Ui,
    subject: Subject,
    property: InspectorProperty,
    start_captured: bool,
) -> WidgetHandle<TextField> {
    mount_with(grid, shared, actions, ui, subject, property, start_captured, move |grid, field| (grid.add(bounds, Fit::Control, field), ())).0
}

pub(super) fn mount_with<T>(
    grid: &mut GridBuilder<'_>,
    shared: &Shared,
    actions: &Actions,
    ui: &mut Ui,
    subject: Subject,
    property: InspectorProperty,
    start_captured: bool,
    install: impl FnOnce(&mut GridBuilder<'_>, TextField) -> (WidgetHandle<TextField>, T),
) -> (WidgetHandle<TextField>, T) {
    let origin = NumericOrigin::Inspector;
    let initial = subject
        .get()
        .map(|id| shared.lock().expect("numeric subject").inspector_text(id, property))
        .unwrap_or_default();
    let mut field = TextField::new().with_text(initial).with_text_align(TextAlign::Right).with_max_len(Some(128));
    field.set_select_all_on_capture(true);
    field.set_start_captured(start_captured);
    let editing_key = Rc::new(Cell::new(None));

    // Raw input, submission and cancellation keep the same qualified subject.
    let target = subject.clone();
    let session = editing_key.clone();
    let send = actions.clone();
    field.set_on_change(move |raw| {
        if let Some(key) = session.get().or_else(|| target.key(property)) {
            session.set(Some(key));
            send(Command::NumericInput(key, origin, raw.into()));
        }
    });

    let target = subject.clone();
    let session = editing_key.clone();
    let send = actions.clone();
    field.set_on_submit(move |raw| {
        if let Some(key) = session.take().or_else(|| target.key(property)) {
            send(Command::NumericSubmit(key, origin, raw.into()));
        }
    });

    // Projection updates the existing editor; it never replaces its live draft.
    let (handle, installed) = install(grid, field);
    let target = subject.clone();
    let send = actions.clone();
    let session = editing_key;
    grid.tree
        .update_widget(&handle, |field, _| {
            field.set_on_cancel_with_cause(move |cause| {
                let key = session.take().or_else(|| target.key(property));
                if cause == halcyon::widgets::text_field::TextFieldCancelCause::Escape
                    && let Some(key) = key
                {
                    send(Command::NumericCancel(key, origin));
                }
            });
        })
        .expect("retained numeric cancellation owner");
    let current = subject.clone();
    let feedback = handle.clone();
    ui.projections.push(Box::new(move |tree, model| {
        let key = current.key(property);
        let validation = if key.is_some_and(|key| model.numeric_error(key).is_some()) {
            halcyon::core::theme::ControlValidationState::Error
        } else {
            halcyon::core::theme::ControlValidationState::Neutral
        };
        let pending = key.is_some_and(|key| model.numeric_pending(key));
        tree.update_widget(&feedback, |field, effects| {
            if field.set_feedback(validation, pending) {
                effects.invalidate_paint();
            }
        })
        .expect("retained numeric feedback");
    }));
    let retained = handle.clone();
    ui.projections.push(Box::new(move |tree, model| {
        let id = subject.get();
        let raw = id.map(|id| model.inspector_text(id, property)).unwrap_or_default();
        tree.set_text_field_text(&retained, &raw).expect("retained numeric input");
        let enabled = id
            .and_then(|id| model.point(id))
            .is_some_and(|point| !matches!(property, InspectorProperty::Point(super::model::PointField::Setpoint)) || point.has_setpoint());
        tree.request_widget_enabled_handle(&retained, enabled).expect("numeric availability");
    }));
    (handle, installed)
}
