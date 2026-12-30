//! Fictitious worksheet observations, not recommendations or clinical calculation.

pub(crate) struct Goal {
    pub priority:  &'static str,
    pub structure: &'static str,
    pub measure:   &'static str,
    pub key:       &'static str,
    pub limit_key: &'static str,
    pub limit:     f64,
    pub current:   f64,
    pub at_least:  bool,
}

impl Goal {
    pub fn met(&self, model: &super::Model) -> bool {
        let value = model.fields[&super::FieldKey(self.key)].value.number();
        let limit = model.fields[&super::FieldKey(self.limit_key)].value.number();
        if self.at_least { value >= limit } else { value <= limit }
    }
}

pub(crate) const GOALS: [Goal; 8] = [
    Goal {
        priority:  "1",
        structure: "PTV 60",
        measure:   "D95%",
        key:       "goal.ptv60",
        limit_key: "goal.limit.ptv60",
        limit:     57.0,
        current:   57.6,
        at_least:  true,
    },
    Goal {
        priority:  "1",
        structure: "Spinal cord",
        measure:   "Max",
        key:       "goal.cord",
        limit_key: "goal.limit.cord",
        limit:     45.0,
        current:   38.2,
        at_least:  false,
    },
    Goal {
        priority:  "3",
        structure: "Parotid L",
        measure:   "Mean",
        key:       "goal.parotid.l",
        limit_key: "goal.limit.parotid.l",
        limit:     26.0,
        current:   27.4,
        at_least:  false,
    },
    Goal {
        priority:  "3",
        structure: "Parotid R",
        measure:   "Mean",
        key:       "goal.parotid.r",
        limit_key: "goal.limit.parotid.r",
        limit:     26.0,
        current:   22.9,
        at_least:  false,
    },
    Goal {
        priority:  "2",
        structure: "Brainstem",
        measure:   "Max",
        key:       "goal.brainstem",
        limit_key: "goal.limit.brainstem",
        limit:     54.0,
        current:   41.6,
        at_least:  false,
    },
    Goal {
        priority:  "3",
        structure: "Mandible",
        measure:   "Max",
        key:       "goal.mandible",
        limit_key: "goal.limit.mandible",
        limit:     70.0,
        current:   51.3,
        at_least:  false,
    },
    Goal {
        priority:  "3",
        structure: "Larynx",
        measure:   "Mean",
        key:       "goal.larynx",
        limit_key: "goal.limit.larynx",
        limit:     40.0,
        current:   31.6,
        at_least:  false,
    },
    Goal {
        priority:  "3",
        structure: "Oral cavity",
        measure:   "Mean",
        key:       "goal.oral",
        limit_key: "goal.limit.oral",
        limit:     35.0,
        current:   29.8,
        at_least:  false,
    },
];
