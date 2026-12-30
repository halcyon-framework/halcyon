//! Ordinary retained TextFields; only owned intents cross into application settlement.

use super::{
    commands::{Actions, Command, NumericKey, NumericOrigin},
    layout::{Fit, GridBuilder},
    model::{InspectorProperty, PointId, Shared},
    ui::Ui,
};
use halcyon::{
    core::{
        paragraph::TextAlign,
        widget_tree::{WidgetHandle, WidgetTree},
    },
    widgets::text_field::TextField,
};
use std::{cell::Cell, rc::Rc};

#[derive(Clone)]
pub(super) enum Subject {
    Fixed(PointId),
    Inspector(Rc<Cell<Option<PointId>>>),
}

impl Subject {
    fn get(&self) -> Option<PointId> {
        match self {
            Self::Fixed(id) => Some(*id),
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
    let origin = if matches!(&subject, Subject::Fixed(_)) {
        NumericOrigin::PointRow
    } else {
        NumericOrigin::Inspector
    };
    let initial = subject
        .get()
        .map(|id| shared.lock().expect("numeric subject").inspector_text(id, property))
        .unwrap_or_default();
    let mut field = TextField::new().with_text(initial).with_text_align(TextAlign::Right).with_max_len(Some(128));
    field.set_select_all_on_capture(true);
    field.set_start_captured(start_captured);

    // Raw input, submission and cancellation keep the same qualified subject.
    let target = subject.clone();
    let send = actions.clone();
    field.set_on_change(move |raw| {
        if let Some(key) = target.key(property) {
            send(Command::NumericInput(key, origin, raw.into()));
        }
    });

    let target = subject.clone();
    let send = actions.clone();
    field.set_on_submit(move |raw| {
        if let Some(key) = target.key(property) {
            send(Command::NumericSubmit(key, origin, raw.into()));
        }
    });

    // Projection updates the existing editor; it never replaces its live draft.
    let handle = grid.add(bounds, if origin == NumericOrigin::PointRow { Fit::Fill } else { Fit::Control }, field);
    let target = subject.clone();
    let send = actions.clone();
    let owner = handle.clone();
    grid.tree
        .update_widget(&handle, |field, _| {
            field.set_on_cancel(move || {
                // Settlement reads this mount's actual branch, so structural hiding
                // cannot turn the ordinary CaptureLeave callback into an Escape.
                if let Some(key) = target.key(property) {
                    send(Command::NumericLeave(key, origin, owner.clone()));
                }
            });
        })
        .expect("retained numeric cancellation owner");
    let current = subject.clone();
    super::presentation::field_tone(ui, handle.clone(), move |model| {
        let key = current.key(property)?;
        if model.numeric_error(key).is_some() {
            Some(super::presentation::Tone::Error)
        } else if model.inspector.raw.contains_key(&(key.point, key.property))
            || matches!(key.property,InspectorProperty::Point(field) if model.point(key.point).is_some_and(|point|point.draft.contains_key(&field)))
        {
            Some(super::presentation::Tone::Pending)
        } else {
            None
        }
    });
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
    handle
}

pub(super) fn leave_preserves_draft(tree: &WidgetTree, owner: &WidgetHandle<TextField>) -> bool {
    let Ok(node) = tree.resolve_widget(owner) else {
        // A retired mount cannot cancel input belonging to a later subject.
        return true;
    };
    let mut current = Some(node);
    while let Some(node) = current {
        if !tree.node(node).expect("live numeric ancestry").widget().focus_branch_visible() {
            return true;
        }
        current = tree.parent(node);
    }
    false
}
