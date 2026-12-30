//! Raw numeric input is distinct from a validated point or setting draft.

use super::{
    super::commands::{NumericKey, NumericOrigin},
    InspectorProperty, Model, Point, PointField, Value,
};

impl Model {
    pub fn numeric_error(&self, key: NumericKey) -> Option<&str> {
        self.inspector.errors.get(&(key.point, key.property)).map(String::as_str)
    }

    fn qualify_numeric(&self, key: NumericKey, origin: NumericOrigin) -> Result<&Point, String> {
        // Resolve identity and the inspector's original subject before any edit.
        let point = self.point(key.point).ok_or("This point was removed")?;
        if origin == NumericOrigin::Inspector && self.selected_point != Some(key.point) {
            return Err("The inspected point changed".into());
        }

        match key.property {
            InspectorProperty::Point(PointField::Low | PointField::High) => Ok(point),
            InspectorProperty::Point(PointField::Setpoint) if point.has_setpoint() => Ok(point),
            InspectorProperty::Setting(_) if origin == NumericOrigin::Inspector => Ok(point),
            _ => Err("This value is read-only".into()),
        }
    }

    pub fn input_numeric(&mut self, key: NumericKey, origin: NumericOrigin, raw: String) -> Result<(), String> {
        let point = self.qualify_numeric(key, origin)?;

        if raw.len() > 128 {
            return Err("Numeric input is limited to 128 bytes".into());
        }

        // Compare with accepted data, including staged values, before the raw overlay.
        let accepted = self.inspector_accepted_text_for_point(point, key.property);
        let slot = (key.point, key.property);
        let restored = raw == accepted;
        let changed = if restored {
            self.inspector.raw.remove(&slot).is_some()
        } else if self.inspector.raw.get(&slot) != Some(&raw) {
            self.inspector.raw.insert(slot, raw);
            true
        } else {
            false
        };
        let cleared_error = (changed || restored) && self.inspector.errors.remove(&slot).is_some();
        if changed || cleared_error {
            self.data_changed();
        }

        Ok(())
    }

    pub fn submit_numeric(&mut self, key: NumericKey, origin: NumericOrigin, raw: String) -> Result<(), String> {
        self.input_numeric(key, origin, raw.clone())?;
        let result = raw
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or_else(|| "Enter a finite number".to_owned())
            .and_then(|number| self.stage_property(key.point, key.property, Value::Number(number)));
        if let Err(error) = &result {
            self.inspector.errors.insert((key.point, key.property), error.clone());
        }

        self.data_changed();

        result
    }

    pub fn cancel_numeric(&mut self, key: NumericKey, origin: NumericOrigin) -> Result<(), String> {
        self.qualify_numeric(key, origin)?;
        let slot = (key.point, key.property);
        if self.inspector.raw.remove(&slot).is_some() | self.inspector.errors.remove(&slot).is_some() {
            self.data_changed();
        }

        Ok(())
    }

    pub(super) fn stage_numeric_inputs(&mut self) -> Result<(), String> {
        let inputs = self.inspector.raw.clone();
        for ((point, property), raw) in inputs {
            // Apply owns every extant point, including a draft currently filtered out.
            let origin = if matches!(property, InspectorProperty::Point(_)) {
                NumericOrigin::PointRow
            } else {
                NumericOrigin::Inspector
            };
            let key = NumericKey { point, property };
            if matches!(property, InspectorProperty::Setting(_)) {
                let number = raw.trim().parse::<f64>().ok().filter(|n| n.is_finite()).ok_or("Enter a finite number")?;
                self.stage_property(point, property, Value::Number(number))?;
            } else {
                self.submit_numeric(key, origin, raw)?;
            }
        }

        Ok(())
    }
}
