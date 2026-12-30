//! Per-point inspector drafts share the point table's typed fields and subject.

use super::{Edit, Model, PointField, PointId, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Setting {
    Master,
    Output,
    OnDelay,
    OffDelay,
    RawLow,
    RawHigh,
    ScaledLow,
    ScaledHigh,
    Damping,
    Cutoff,
    P,
    I,
    D,
    Totaliser,
    Unit,
}

impl Setting {
    pub fn initial(self) -> Value {
        match self {
            Self::Master | Self::Unit => Value::Choice(0),
            Self::Totaliser => Value::Flag(true),
            Self::Cutoff => Value::Flag(false),
            other => Value::Number(match other {
                Self::Output => 48.0,
                Self::OnDelay => 2.0,
                Self::OffDelay => 5.0,
                Self::RawLow => 4.0,
                Self::RawHigh => 20.0,
                Self::ScaledHigh => 600.0,
                Self::Damping => 1.0,
                Self::P => 1.5,
                Self::I => 144.0,
                _ => 0.0,
            }),
        }
    }

    fn admits(self, value: &Value) -> bool {
        match (self, value) {
            (Self::Master, Value::Choice(i)) => *i < 2,
            (Self::Unit, Value::Choice(i)) => *i < 3,
            (Self::Totaliser | Self::Cutoff, Value::Flag(_)) => true,
            (Self::Master | Self::Unit | Self::Totaliser | Self::Cutoff, _) => false,
            (Self::Output, Value::Number(n)) => n.is_finite() && (0.0..=100.0).contains(n),
            (_, Value::Number(n)) => n.is_finite() && (0.0..=1_000_000.0).contains(n),
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum InspectorProperty {
    Point(PointField),
    Setting(Setting),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct InspectorState {
    pub raw:           BTreeMap<(PointId, InspectorProperty), String>,
    values:            BTreeMap<(PointId, Setting), Value>,
    committed:         BTreeMap<(PointId, Setting), Value>,
    pub(super) errors: BTreeMap<(PointId, InspectorProperty), String>,
}

impl InspectorState {
    pub fn value(&self, id: PointId, setting: Setting) -> Value {
        self.values.get(&(id, setting)).cloned().unwrap_or_else(|| setting.initial())
    }

    pub fn dirty(&self, id: PointId) -> bool {
        self.values
            .iter()
            .any(|(&(subject, setting), _)| subject == id && self.setting_pending(id, setting))
            || self.errors.keys().any(|(subject, _)| *subject == id)
            || self.raw.keys().any(|(subject, _)| *subject == id)
    }

    fn setting_pending(&self, id: PointId, setting: Setting) -> bool {
        self.value(id, setting) != self.committed.get(&(id, setting)).cloned().unwrap_or_else(|| setting.initial())
    }

    pub fn validate(&self) -> Result<(), String> {
        if let Some(error) = self.errors.values().next() {
            return Err(error.clone());
        }

        Ok(())
    }

    pub fn apply(&mut self) {
        self.committed = self.values.clone();
        self.raw.clear();
    }

    pub fn revert(&mut self) {
        self.values = self.committed.clone();
        self.raw.clear();
        self.errors.clear();
    }

    pub fn remove(&mut self, id: PointId) {
        self.raw.retain(|(subject, _), _| *subject != id);
        self.values.retain(|(subject, _), _| *subject != id);
        self.committed.retain(|(subject, _), _| *subject != id);
        self.errors.retain(|(subject, _), _| *subject != id);
    }
}

impl Model {
    pub fn inspector_text(&self, id: PointId, property: InspectorProperty) -> String {
        let Some(point) = self.point(id) else { return String::new() };
        self.inspector_text_for_point(point, property)
    }

    pub fn inspector_text_for_point(&self, point: &super::Point, property: InspectorProperty) -> String {
        if let Some(raw) = self.inspector.raw.get(&(point.id, property)) {
            return raw.clone();
        }

        self.inspector_accepted_text_for_point(point, property)
    }

    pub(super) fn inspector_accepted_text_for_point(&self, point: &super::Point, property: InspectorProperty) -> String {
        let value = match property {
            InspectorProperty::Point(PointField::Mode) => return point.mode().into(),
            InspectorProperty::Point(PointField::Setpoint) if !point.has_setpoint() => return "—".into(),
            InspectorProperty::Point(field) => point.number(field),
            InspectorProperty::Setting(setting) => {
                return match self.inspector.value(point.id, setting) {
                    Value::Number(number) => numeric_display(number, 1),
                    _ => String::new(),
                };
            }
        };

        numeric_display(value, 2)
    }

    pub fn numeric_pending(&self, key: super::super::commands::NumericKey) -> bool {
        self.point(key.point).is_some_and(|point| self.numeric_pending_for_point(point, key.property))
    }

    pub fn numeric_pending_for_point(&self, point: &super::Point, property: InspectorProperty) -> bool {
        self.inspector.raw.contains_key(&(point.id, property))
            || match property {
                InspectorProperty::Point(field) => point.draft.contains_key(&field),
                InspectorProperty::Setting(setting) => self.inspector.setting_pending(point.id, setting),
            }
    }

    pub fn edit_inspector_value(&mut self, subject: PointId, property: InspectorProperty, value: Value) -> Result<(), String> {
        if self.selected_point != Some(subject) || self.point(subject).is_none() {
            return Err("The inspected point changed".into());
        }

        self.stage_property(subject, property, value)
    }

    pub(super) fn stage_property(&mut self, subject: PointId, property: InspectorProperty, value: Value) -> Result<(), String> {
        if self.point(subject).is_none() {
            return Err("This point was removed".into());
        }

        match property {
            InspectorProperty::Point(field) => {
                let edit = match (field, value) {
                    (PointField::Mode, Value::Choice(i)) => Edit::Choice(super::MODES.get(i).ok_or("Choose an offered mode")?.to_string()),
                    (_, Value::Number(n)) => Edit::Number(n),
                    _ => return Err("The point property requires its declared type".into()),
                };
                self.edit_point(subject, field, edit)?;
            }

            InspectorProperty::Setting(setting) => {
                if !setting.admits(&value) {
                    return Err("The setting is outside its admitted type or range".into());
                }

                let mut candidate = self.inspector.clone();
                candidate.values.insert((subject, setting), value);
                for (low, high) in [(Setting::RawLow, Setting::RawHigh), (Setting::ScaledLow, Setting::ScaledHigh)] {
                    if candidate.value(subject, low).number() >= candidate.value(subject, high).number() {
                        return Err("The lower scaling limit must be below the upper limit".into());
                    }
                }

                self.inspector = candidate;
                self.data_changed();
            }
        }

        self.inspector.raw.remove(&(subject, property));
        self.inspector.errors.remove(&(subject, property));
        Ok(())
    }
}

// Preserve ordinary precision, but never turn an accepted finite value into an
// over-capacity decimal tail or silently round a nonzero magnitude to zero.
fn numeric_display(value: f64, precision: usize) -> String {
    let fixed = format!("{value:.precision$}");
    if fixed.len() > 128 || (value != 0.0 && fixed.parse::<f64>() == Ok(0.0)) {
        format!("{value:e}")
    } else {
        fixed
    }
}
