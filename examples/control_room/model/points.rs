use std::collections::BTreeMap;

pub(crate) const MODES: [&str; 4] = ["Manual", "Auto", "Cascade", "Monitor"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum PointField {
    Value,
    Low,
    High,
    Setpoint,
    Mode,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Edit {
    Number(f64),
    Choice(String),
}

#[derive(Debug, Clone)]
pub(crate) struct Point {
    pub id:            PointId,
    pub tag:           String,
    pub description:   String,
    pub unit:          &'static str,
    pub value:         f64,
    pub low:           f64,
    pub high:          f64,
    pub setpoint:      f64,
    pub mode:          String,
    pub available:     bool,
    pub acknowledged:  bool,
    pub revision:      u64,
    pub draft:         BTreeMap<PointField, Edit>,
    pub signal_origin: f64,
    pub signal_span:   f64,
}

impl Point {
    pub fn number(&self, field: PointField) -> f64 {
        if let Some(Edit::Number(value)) = self.draft.get(&field) {
            return *value;
        }

        match field {
            PointField::Value => self.value,
            PointField::Low => self.low,
            PointField::High => self.high,
            PointField::Setpoint => self.setpoint,
            PointField::Mode => 0.0,
        }
    }

    pub fn mode(&self) -> &str {
        match self.draft.get(&PointField::Mode) {
            Some(Edit::Choice(value)) => value,
            _ => &self.mode,
        }
    }

    pub fn alarm(&self) -> bool {
        self.available && (self.value < self.low || self.value > self.high)
    }

    pub fn has_setpoint(&self) -> bool {
        self.mode() != "Monitor"
    }

    pub fn stage(&mut self, field: PointField, edit: Edit) -> Result<bool, String> {
        if field == PointField::Setpoint && !self.has_setpoint() {
            return Err("Monitor points have no setpoint".into());
        }

        match (&edit, field) {
            (Edit::Choice(value), PointField::Mode) if MODES.contains(&value.as_str()) => {}
            (Edit::Number(value), field) if field != PointField::Mode && value.is_finite() => {
                let low = if field == PointField::Low { *value } else { self.number(PointField::Low) };
                let high = if field == PointField::High { *value } else { self.number(PointField::High) };
                if low >= high {
                    return Err("Low limit must be less than high limit".into());
                }

                if field == PointField::Setpoint && !((low)..=high).contains(value) {
                    return Err("Setpoint must lie inside the limits".into());
                }
            }

            _ => return Err("The cell requires a finite number or an offered mode".into()),
        }

        if self.draft.get(&field) == Some(&edit) {
            return Ok(false);
        }

        let equal = match (&edit, field) {
            (Edit::Choice(value), PointField::Mode) => value == &self.mode,
            (Edit::Number(value), PointField::Value) => *value == self.value,
            (Edit::Number(value), PointField::Low) => *value == self.low,
            (Edit::Number(value), PointField::High) => *value == self.high,
            (Edit::Number(value), PointField::Setpoint) => *value == self.setpoint,
            _ => false,
        };
        if equal {
            self.draft.remove(&field);
        } else {
            self.draft.insert(field, edit);
        }

        self.revision += 1;
        Ok(true)
    }

    pub fn validate(&self) -> Result<(), String> {
        let (low, high, target) = (self.number(PointField::Low), self.number(PointField::High), self.number(PointField::Setpoint));
        if low >= high || (self.has_setpoint() && (target < low || target > high)) {
            Err(format!("{} has inconsistent limits or setpoint", self.tag))
        } else {
            Ok(())
        }
    }

    pub fn apply(&mut self) {
        for (field, value) in std::mem::take(&mut self.draft) {
            match (field, value) {
                (PointField::Value, Edit::Number(value)) => self.value = value,
                (PointField::Low, Edit::Number(value)) => self.low = value,
                (PointField::High, Edit::Number(value)) => self.high = value,
                (PointField::Setpoint, Edit::Number(value)) => self.setpoint = value,
                (PointField::Mode, Edit::Choice(value)) => self.mode = value,
                _ => unreachable!("staging qualifies the field and value together"),
            }
        }

        self.revision += 1;
    }
}

pub(super) fn seed() -> Vec<Point> {
    let rows = [
        ("PT-2101", "Suction pressure", 12.40, "bar", 10.0, 16.0, "Auto", 12.50),
        ("PT-2102", "Discharge pressure", 64.30, "bar", 40.0, 68.0, "Auto", 64.00),
        ("TI-2102A", "Bearing temp. NDE", 78.2, "°C", 0.0, 85.0, "Monitor", 78.2),
        ("TI-2102B", "Bearing temp. DE", 86.4, "°C", 0.0, 85.0, "Monitor", 85.0),
        ("TT-2103", "Aftercooler outlet", 112.4, "°C", 60.0, 125.0, "Auto", 110.0),
        ("FI-2102", "Export flow", 408.0, "m³/h", 300.0, 480.0, "Cascade", 410.0),
        ("FI-2104", "Recycle flow", 31.2, "m³/h", 0.0, 80.0, "Auto", 0.0),
        ("VI-2102A", "Vibration DE", 2.84, "mm/s", 0.0, 4.5, "Monitor", 2.84),
        ("VI-2102B", "Vibration NDE", 2.51, "mm/s", 0.0, 4.5, "Monitor", 2.51),
        ("PDI-2106", "Seal gas ΔP", 6.85, "bar", 4.0, 10.0, "Auto", 7.0),
        ("PI-2151", "Lube oil pressure", 2.38, "bar", 1.80, 3.20, "Monitor", 2.38),
        ("TI-2152", "Lube oil temp.", 52.7, "°C", 40.0, 65.0, "Auto", 50.0),
        ("LI-2155", "Oil reservoir level", 71.5, "%", 40.0, 90.0, "Auto", 70.0),
        ("ZI-2102", "Axial displacement", 0.12, "mm", -0.40, 0.40, "Monitor", 0.12),
    ];
    (0..64)
        .map(|index| {
            let (tag, description, value, unit, low, high, mode, setpoint) = rows[index % rows.len()];
            // Only the authored bearing-temperature point starts in alarm.
            // Additional local points are distinct records, not copied alarms.
            let value = if index >= rows.len() && (value < low || value > high) { (low + high) * 0.5 } else { value };
            let mut point = Point {
                id: PointId(index as u64 + 1),
                tag: if index < rows.len() { tag.into() } else { format!("SP-{:04}", 3000 + index) },
                description: if index < rows.len() { description.into() } else { format!("Local sample point {}", index + 1) },
                unit,
                value,
                low,
                high,
                setpoint,
                mode: mode.into(),
                available: true,
                acknowledged: false,
                revision: 1,
                draft: BTreeMap::new(),
                signal_origin: value,
                signal_span: high - low,
            };
            if index == 6 {
                point.draft.insert(PointField::High, Edit::Number(220.0));
            }

            point
        })
        .collect()
}

pub(super) fn blank(id: PointId) -> Point {
    Point {
        id,
        tag: format!("SP-{:04}", id.0 + 3000),
        description: "New local point".into(),
        unit: "%",
        value: 50.0,
        low: 0.0,
        high: 100.0,
        setpoint: 50.0,
        mode: "Auto".into(),
        available: true,
        acknowledged: false,
        revision: 1,
        draft: BTreeMap::new(),
        signal_origin: 50.0,
        signal_span: 100.0,
    }
}
