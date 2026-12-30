//! Unit conversion and linked deltas for the sample's three authored offsets.

use super::{Field, FieldKey, Model, Rule, Value};

const AXES: [FieldKey; 3] = [FieldKey("vector.tx"), FieldKey("vector.ty"), FieldKey("vector.tz")];
type Updates = Vec<(FieldKey, Field, Field)>;

impl Model {
    fn offset_candidates(&self, values: impl Iterator<Item = (FieldKey, f64)>) -> Result<Updates, String> {
        values
            .map(|(key, value)| {
                let before = self.fields.get(&key).ok_or("The offset field is no longer available")?.clone();
                let Rule::Number { min, max, decimals } = before.rule else {
                    return Err("The offset requires a number".into());
                };
                if before.error.is_some() || !value.is_finite() || !(min..=max).contains(&value) {
                    return Err("Complete the finite offsets before changing their units or linked values".into());
                }

                let mut after = before.clone();
                after.value = Value::Number(value);
                after.raw = format!("{value:.decimals$}");
                Ok((key, before, after))
            })
            .collect()
    }

    pub(super) fn offset_text_updates(&self, key: FieldKey, raw: &str) -> Result<Updates, String> {
        if !AXES.contains(&key) || !self.fields.get(&FieldKey("vector.offset.link")).is_some_and(|field| field.value.flag()) {
            return Ok(Vec::new());
        }

        let Some(value) = raw.parse::<f64>().ok().filter(|value| value.is_finite() && value.abs() <= 1e6) else {
            return Ok(Vec::new());
        };
        let delta = value - self.fields[&key].value.number();
        self.offset_candidates(
            AXES.into_iter()
                .filter(|axis| *axis != key)
                .map(|axis| (axis, self.fields[&axis].value.number() + delta)),
        )
    }

    pub(super) fn offset_unit_updates(&self, key: FieldKey, value: &Value) -> Result<Updates, String> {
        if key != FieldKey("vector.offset.unit") {
            return Ok(Vec::new());
        }

        let Value::Choice(next) = value else {
            return Err("Choose cm or mm".into());
        };
        if *next > 1 {
            return Err("Choose cm or mm".into());
        }

        let current = self.fields[&key].value.choice();
        if current == *next {
            return Ok(Vec::new());
        }

        let factor = if *next == 1 { 10.0 } else { 0.1 };
        self.offset_candidates(AXES.into_iter().map(|axis| (axis, self.fields[&axis].value.number() * factor)))
    }
}
