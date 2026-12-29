//! Full candidate admission observes document limits and stable reference targets.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::{DESIGN_VERSION, Design, DesignError, Key, LIMITS, Node, ROOT};
use crate::catalog::{Choice, WidgetKind, WidgetSpec};

impl Design {
    /// Decode and validate the same bounded JSON shape used by Snapshot.
    pub fn from_json(bytes: &[u8]) -> Result<Self, DesignError> {
        if bytes.len() > LIMITS.design_bytes {
            return Err(DesignError::design("size", "document exceeds the byte limit"));
        }
        let document: Self = serde_json::from_slice(bytes).map_err(|error| DesignError::design("json", error.to_string()))?;
        document.validate()?;

        Ok(document)
    }

    /// Validate typed data before making it current.
    ///
    /// Includes persisted bounds, tree order, property ranges and forward links.
    pub fn validate(&self) -> Result<(), DesignError> {
        if self.version != DESIGN_VERSION {
            return Err(DesignError::design("version", format!("expected {DESIGN_VERSION}, got {}", self.version)));
        }
        if self.root.key.as_str() != ROOT || !self.direction_is_permanent() {
            return Err(DesignError::design("root", "expected the permanent root Flex column"));
        }

        let mut entries = BTreeMap::new();
        let mut links = Vec::new();
        visit(&self.root, 0, &mut entries, &mut links)?;
        for (label, target) in links {
            match entries.get(target) {
                Some(kind) if kind.accepts_label_target() => {}
                Some(_) => return Err(DesignError::new(label, "target", format!("{target} is not a linkable control"))),
                None => return Err(DesignError::new(label, "target", format!("missing control {target}"))),
            }
        }

        let bytes = serde_json::to_vec(self).map_err(|error| DesignError::design("json", error.to_string()))?;
        if bytes.len() > LIMITS.design_bytes {
            return Err(DesignError::design("size", "encoded document exceeds the byte limit"));
        }

        Ok(())
    }
}

fn valid_key(key: &str) -> bool {
    !key.trim().is_empty() && key.len() <= LIMITS.key_bytes && !key.chars().any(char::is_control)
}

fn visit<'a>(node: &'a Node, depth: usize, entries: &mut BTreeMap<&'a Key, WidgetKind>, links: &mut Vec<(&'a Key, &'a Key)>) -> Result<(), DesignError> {
    let invalid = |field, reason| DesignError::new(&node.key, field, reason);
    if depth > LIMITS.depth || entries.len() >= LIMITS.nodes {
        return Err(invalid("slots", "document exceeds node or nesting limit"));
    }
    if !valid_key(node.key.as_str()) {
        return Err(invalid("key", "expected a nonblank key within the byte limit and without control characters"));
    }
    if entries.insert(&node.key, node.widget.kind()).is_some() {
        return Err(invalid("key", "duplicate document key"));
    }

    let layout = node.placement();
    if ![layout.grow, layout.shrink, layout.basis].into_iter().all(|n| (0.0..=4096.0).contains(&n)) {
        return Err(invalid("flex", "grow, shrink and basis must be finite and between 0 and 4096"));
    }
    for (field, value) in [("hint", &node.hint), ("note", &node.note)] {
        if value.as_ref().is_some_and(|text| text.len() > LIMITS.text_bytes) {
            return Err(invalid(field, "text exceeds the byte limit"));
        }
    }
    validate_properties(node)?;
    if let WidgetSpec::Label(config) = &node.widget {
        if let Some(target) = &config.target {
            links.push((&node.key, target));
        }
    }

    let names = node.slot_names();
    for (slot, children) in &node.slots {
        if !names.contains(&slot.as_str()) {
            return Err(DesignError::new(&node.key, "slots", format!("unknown content slot {slot:?}")));
        }
        for child in children {
            visit(child, depth + 1, entries, links)?;
        }
    }

    Ok(())
}

fn bounds(key: &Key, field: &str, value: &Value) -> Result<(), DesignError> {
    match value {
        Value::String(value) if value.len() > LIMITS.text_bytes => return Err(DesignError::new(key, field, "text exceeds the byte limit")),
        Value::Array(values) => {
            if values.len() > LIMITS.entries {
                return Err(DesignError::new(key, field, "list exceeds the entry limit"));
            }
            for value in values {
                bounds(key, field, value)?;
            }
        }
        Value::Object(values) => {
            for (field, value) in values {
                bounds(key, field, value)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn validate_properties(node: &Node) -> Result<(), DesignError> {
    let invalid = |field, reason| DesignError::new(&node.key, field, reason);
    let extent = |number: f32| (1.0..=4096.0).contains(&number);
    let font = |number: f32| (1.0..=128.0).contains(&number);
    let numeric = |number: f64| (-1_000_000.0..=1_000_000.0).contains(&number);
    let range = |min: f64, max: f64, value: f64| numeric(min) && numeric(max) && min < max && (min..=max).contains(&value);
    let in_range = |min: f32, max: f32, value: f32| range(f64::from(min), f64::from(max), f64::from(value));
    let choices = |entries: &[Choice]| {
        let mut values = BTreeSet::new();
        entries
            .iter()
            .all(|entry| !entry.label.trim().is_empty() && !entry.value.is_empty() && values.insert(&entry.value))
    };
    let choice = |entries: &[Choice], value: &Option<String>| value.as_ref().is_none_or(|value| entries.iter().any(|entry| &entry.value == value));

    match &node.widget {
        WidgetSpec::Flex(p) if !(0.0..=4096.0).contains(&p.spacing) => return Err(invalid("spacing", "expected finite nonnegative spacing up to 4096")),
        WidgetSpec::Container(p) if !p.width.is_none_or(extent) || !p.height.is_none_or(extent) => {
            return Err(invalid("width/height", "expected logical extents between 1 and 4096"));
        }
        WidgetSpec::WindowRegion(p) if !p.width.is_none_or(extent) || !p.height.is_none_or(extent) => {
            return Err(invalid("width/height", "expected logical extents between 1 and 4096"));
        }
        WidgetSpec::Card(p) if !(0.0..=128.0).contains(&p.radius) => return Err(invalid("radius", "expected finite radius between 0 and 128")),
        WidgetSpec::TabLayout(p) => {
            let mut keys = BTreeSet::new();
            if p.panels.is_empty()
                || p.panels
                    .iter()
                    .any(|panel| !valid_key(&panel.key) || panel.label.trim().is_empty() || !keys.insert(&panel.key))
            {
                return Err(invalid("panels", "expected nonempty titled panels with distinct valid slot keys"));
            }
            if !keys.contains(&p.selected) {
                return Err(invalid("selected", "selected panel does not exist"));
            }
        }
        WidgetSpec::SplitLayout(p) if !(0.1..=0.9).contains(&p.ratio) => return Err(invalid("ratio", "expected a finite split ratio between 0.1 and 0.9")),
        WidgetSpec::ComboBox(p) => {
            if !choices(&p.options) || (!p.allow_empty && p.options.is_empty()) {
                return Err(invalid("options", "expected distinct nonempty values, nonblank labels and an available choice"));
            }
            if !choice(&p.options, &p.value) || !choice(&p.options, &p.default) {
                return Err(invalid("value/default", "choice value does not exist"));
            }
            if p.allow_empty && p.empty_label.trim().is_empty() {
                return Err(invalid("empty_label", "empty choice needs a label"));
            }
        }
        WidgetSpec::RadioGroup(p) if p.options.is_empty() || !choices(&p.options) || !choice(&p.options, &p.selected) => {
            return Err(invalid("options/selected", "expected distinct labeled choices and an existing selected value"));
        }
        WidgetSpec::Slider(p) if !in_range(p.min, p.max, p.value) => {
            return Err(invalid("min/max/value", "expected increasing finite bounds and a contained value"));
        }
        WidgetSpec::SpinBox(p)
            if p.min >= p.max || p.min < -1_000_000 || p.max > 1_000_000 || !(p.min..=p.max).contains(&p.value) || !(1..=1_000_000).contains(&p.step) =>
        {
            return Err(invalid("min/max/step/value", "expected increasing integer bounds, a positive step and a contained value"));
        }
        WidgetSpec::RangeSlider(p) if !in_range(p.min, p.max, p.low) || !in_range(p.min, p.max, p.high) || p.low > p.high => {
            return Err(invalid("min/max/low/high", "expected increasing finite bounds and an ordered contained range"));
        }
        WidgetSpec::Label(p) if !p.size.is_none_or(font) => return Err(invalid("size", "expected a logical font size between 1 and 128")),
        WidgetSpec::TextBlock(p) if !p.font_size.is_none_or(font) => return Err(invalid("font_size", "expected a logical font size between 1 and 128")),
        WidgetSpec::ProgressBar(p) if !(0.0..=1.0).contains(&p.value) => return Err(invalid("value", "expected a finite unit fraction")),
        WidgetSpec::FixedSpacer(p) if !(0.0..=4096.0).contains(&p.height) => return Err(invalid("height", "expected a finite height between 0 and 4096")),
        WidgetSpec::TimePicker(p) if p.hour >= 24 || p.minute >= 60 || p.second >= 60 => {
            return Err(invalid("time", "hour, minute or second is outside the clock range"));
        }
        WidgetSpec::SegmentedControl(p)
            if p.options.get(p.selected).is_none_or(|option| !option.enabled) || p.options.iter().any(|option| option.label.trim().is_empty()) =>
        {
            return Err(invalid("options/selected", "expected nonblank segments and an enabled selected segment"));
        }
        WidgetSpec::Gauge(p) if !range(p.min, p.max, p.value) => {
            return Err(invalid("min/max/value", "expected increasing finite bounds and a contained value"));
        }
        WidgetSpec::LinearGauge(p) if !range(p.min, p.max, p.value) => {
            return Err(invalid("min/max/value", "expected increasing finite bounds and a contained value"));
        }
        WidgetSpec::Sparkline(p) if p.data.len() < 2 || !p.data.iter().copied().all(numeric) => {
            return Err(invalid("data", "expected at least two finite samples in the supported range"));
        }
        WidgetSpec::TextField(p) if p.initial.contains(['\n', '\r']) => return Err(invalid("initial", "expected a single line of text")),
        _ => {}
    }

    let encoded = serde_json::to_value(&node.widget).map_err(|error| DesignError::new(&node.key, "properties", error.to_string()))?;
    bounds(&node.key, "properties", &encoded)
}
