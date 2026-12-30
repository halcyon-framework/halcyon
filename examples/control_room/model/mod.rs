mod editing;
mod goals;
mod inspector;
mod offsets;
mod points;
mod telemetry;
pub(super) use goals::{GOALS, GoalComparison, compare_goal};

pub(super) use inspector::{InspectorProperty, InspectorState, Setting};
pub(super) use points::{Edit, MODES, Point, PointField, PointId};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
};
pub(super) use telemetry::{CHANNEL_POINTS, DISPLAY_DOMAINS, Telemetry};

pub(super) type Shared = Arc<Mutex<Model>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Anatomy,
    Rows,
    Forms,
    Console,
    Density,
}

impl Page {
    pub const ALL: [Self; 5] = [Self::Anatomy, Self::Rows, Self::Forms, Self::Console, Self::Density];
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|page| *page == self).unwrap()
    }

    pub fn number(self) -> usize {
        self.index() + 1
    }

    pub fn title(self) -> &'static str {
        ["Widget anatomy", "Fields and rows", "Forms", "Complex composition", "Density and nesting"][self.index()]
    }

    pub fn descriptor(self) -> &'static str {
        [
            "Core controls and their states",
            "How controls line up into parameter rows",
            "Rows composed into complete forms and dialogs",
            "Panes docked edge to edge into a working console",
            "Rules for groups, depth, spacing and density",
        ][self.index()]
    }

    pub fn from_number(value: usize) -> Option<Self> {
        value.checked_sub(1).and_then(|index| Self::ALL.get(index)).copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct FieldKey(pub &'static str);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Group {
    Anatomy,
    Parameters,
    Console,
    Session,
    Permit,
    Loop,
    Plan,
    Density,
    Setpoint,
    Trip,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Value {
    Text(String),
    Number(f64),
    Flag(bool),
    Choice(usize),
}

impl Value {
    pub fn number(&self) -> f64 {
        match self {
            Self::Number(value) => *value,
            _ => panic!("numeric field configured with another type"),
        }
    }

    pub fn flag(&self) -> bool {
        match self {
            Self::Flag(value) => *value,
            _ => panic!("Boolean field configured with another type"),
        }
    }

    pub fn choice(&self) -> usize {
        match self {
            Self::Choice(index) => *index,
            _ => panic!("choice field configured with another type"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Rule {
    Text { required: bool },
    Number { min: f64, max: f64, decimals: usize },
    Flag,
    Choice(usize),
}

#[derive(Debug, Clone)]
pub(super) struct Field {
    pub group:     Group,
    pub rule:      Rule,
    pub value:     Value,
    pub committed: Value,
    pub raw:       String,
    committed_raw: String,
    initial:       Value,
    initial_raw:   String,
    pub error:     Option<String>,
}

impl Field {
    pub fn dirty(&self) -> bool {
        self.value != self.committed || self.raw != self.committed_raw
    }

    fn validate(&self) -> Result<(), String> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }

        if matches!(self.rule, Rule::Text { required: true }) && self.raw.trim().is_empty() {
            return Err("This field is required".into());
        }

        if let (Rule::Number { min, max, .. }, Value::Number(value)) = (&self.rule, &self.value) {
            if !value.is_finite() || !(min..=max).contains(&value) {
                return Err(format!("Enter a finite value from {min} to {max}"));
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Filter {
    All,
    Alarms,
    Edited,
}

#[derive(Debug, Clone)]
pub(super) struct Event {
    pub id:      u64,
    pub seconds: u32,
    pub source:  String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub(super) struct Asset {
    pub id:      halcyon::widgets::tabular_view::row::RowId,
    pub tag:     &'static str,
    pub title:   &'static str,
    pub train:   &'static str,
    pub running: bool,
}

#[derive(Debug, Clone)]
pub(super) struct Model {
    pub page:              Page,
    pub fields:            BTreeMap<FieldKey, Field>,
    pub points:            Vec<Point>,
    pub selected_point:    Option<PointId>,
    pub point_filter:      Filter,
    pub point_search:      String,
    pub assets:            Vec<Asset>,
    pub selected_asset:    usize,
    pub asset_search:      String,
    pub equipment_checks:  BTreeMap<u64, bool>,
    pub date_window:       halcyon::model::date_time::DateTimeSelection,
    pub dwell:             halcyon::model::time_value::TimeValue,
    pub gateway_check:     Option<(String, bool)>,
    pub sequence_running:  bool,
    pub shelved_until:     Option<f64>,
    pub inhibited:         bool,
    pub telemetry:         Telemetry,
    pub events:            VecDeque<Event>,
    pub revision:          u64,
    pub data_revision:     u64,
    pub error:             Option<String>,
    pub inspector:         InspectorState,
    pub compressor_target: f64,
    next_point:            u64,
    next_event:            u64,
    undo:                  VecDeque<Vec<(FieldKey, Field)>>,
}

impl Model {
    pub fn new(page: Page) -> Self {
        use halcyon::model::{
            date_time::{DateTimeSelection, DateTimeValue},
            date_value::DateValue,
            time_value::TimeValue,
        };
        let date = DateValue::new(2026, 12, 29).expect("fixed sample date");
        let date_window = DateTimeSelection::DateTimeRange {
            start: DateTimeValue::new(date, TimeValue::new(6, 0, None)).expect("fixed start"),
            end:   DateTimeValue::new(date, TimeValue::new(18, 0, None)).expect("fixed end"),
        };
        let assets = [
            ("K-2101", "Booster compressor", "Train A"),
            ("K-2102", "Export compressor", "Train A"),
            ("K-2201", "Booster compressor", "Train B"),
            ("K-2202", "Export compressor", "Train B"),
            ("K-2301", "Booster compressor", "Train C"),
            ("K-2302", "Export compressor", "Train C"),
            ("P-2150A", "Lube oil pump A", "Utilities"),
            ("P-2150B", "Lube oil pump B", "Utilities"),
            ("E-2110", "Aftercooler", "Train A"),
            ("V-3001", "Separator", "Separation"),
            ("V-3002", "Buffer vessel", "Separation"),
            ("V-3003", "Receiver", "Separation"),
        ]
        .into_iter()
        .map(|(tag, title, train)| Asset {
            id: halcyon::widgets::tabular_view::row::RowId::new(),
            tag,
            title,
            train,
            running: !matches!(tag, "K-2202" | "P-2150B"),
        })
        .collect();
        let mut model = Self {
            page,
            fields: BTreeMap::new(),
            points: points::seed(),
            selected_point: Some(PointId(6)),
            point_filter: Filter::All,
            point_search: String::new(),
            assets,
            selected_asset: 1,
            inspector: InspectorState::default(),
            compressor_target: 62.0,
            asset_search: String::new(),
            equipment_checks: BTreeMap::new(),
            date_window,
            dwell: TimeValue::new(1, 30, Some(0)),
            gateway_check: None,
            sequence_running: false,
            shelved_until: None,
            inhibited: false,
            telemetry: Telemetry::default(),
            events: VecDeque::new(),
            revision: 1,
            data_revision: 1,
            error: None,
            next_point: 65,
            next_event: 16,
            undo: VecDeque::new(),
        };
        for (index, (source, message)) in [
            ("K-2101", "Setpoint changed 1400 → 1420 rpm"),
            ("K-2102", "Bearing temperature high"),
            ("P-2150B", "Standby available"),
            ("E-2110", "Cooling mode automatic"),
            ("V-3001", "Level returned to normal"),
            ("K-2202", "Load sharing enabled"),
            ("U-200", "Shift handover recorded"),
            ("FI-2102", "Flow target changed"),
            ("K-2301", "Local sample started"),
            ("V-3002", "High level acknowledged"),
            ("U-400", "Utility check complete"),
            ("TI-2152", "Temperature stable"),
            ("U-300", "Sample batch accepted"),
            ("U-500", "Meter proving run 1 complete"),
            ("U-500", "Meter proving run 2 complete"),
        ]
        .into_iter()
        .enumerate()
        {
            model.events.push_back(Event {
                id:      15 - index as u64,
                seconds: 12 * 3600 + 54 * 60 + 8 - index as u32 * 265,
                source:  source.into(),
                message: message.into(),
            });
        }

        model
    }

    /// Admit the validation sample once; returning to its page keeps the draft.
    pub fn register_validation_target(&mut self) {
        let key = FieldKey("validation.target");
        if self.fields.contains_key(&key) {
            return;
        }

        self.register(
            key,
            Group::Parameters,
            Value::Number(55.0),
            Rule::Number {
                min:      0.0,
                max:      85.0,
                decimals: 1,
            },
        );
        self.set_value(key, Value::Number(58.5)).expect("admitted pending sample");
    }

    pub fn shared(page: Page) -> Shared {
        Arc::new(Mutex::new(Self::new(page)))
    }

    pub fn changed(&mut self) {
        self.revision += 1;
    }

    pub fn data_changed(&mut self) {
        self.data_revision += 1;
        self.changed();
    }

    pub fn point(&self, id: PointId) -> Option<&Point> {
        self.points.iter().find(|point| point.id == id)
    }

    pub fn register(&mut self, key: FieldKey, group: Group, value: Value, rule: Rule) {
        if let Some(field) = self.fields.get(&key) {
            assert_eq!(field.group, group, "shared field group");
            assert_eq!(field.rule, rule, "shared field schema");
            return;
        }

        let raw = match (&value, &rule) {
            (Value::Number(value), Rule::Number { decimals, .. }) => format!("{value:.decimals$}"),
            (Value::Text(text), _) => text.clone(),
            _ => String::new(),
        };
        let error = match (&value, &rule) {
            (Value::Number(number), Rule::Number { min, max, .. }) if !number.is_finite() || !(min..=max).contains(&number) => {
                Some(format!("Enter a finite value from {min} to {max}"))
            }

            _ => None,
        };
        self.fields.insert(
            key,
            Field {
                group,
                rule,
                value: value.clone(),
                committed: value.clone(),
                raw: raw.clone(),
                committed_raw: raw.clone(),
                initial: value,
                initial_raw: raw,
                error,
            },
        );
    }

    /// Validate only this subject's current raw draft; never apply its group.
    pub fn submit_field_text(&mut self, key: FieldKey, raw: String) -> Result<(), String> {
        self.edit_text(key, raw)?;
        self.fields.get(&key).ok_or("The field is no longer available")?.validate()
    }

    /// Explicit cancellation restores this field's accepted spelling and value only.
    pub fn cancel_field_text(&mut self, key: FieldKey) -> Result<(), String> {
        let field = self.fields.get_mut(&key).ok_or("The field is no longer available")?;
        if !field.dirty() && field.error.is_none() {
            return Ok(());
        }

        field.raw = field.committed_raw.clone();
        field.value = field.committed.clone();
        field.error = None;
        self.changed();
        Ok(())
    }

    pub fn edit_text(&mut self, key: FieldKey, raw: String) -> Result<bool, String> {
        if raw.len() > 16384 {
            return Err("Text is limited to 16384 bytes".into());
        }

        let before = self.fields.get(&key).ok_or("The field is no longer available")?.clone();
        let offsets = self.offset_text_updates(key, &raw)?;
        let relation = raw.trim().parse::<f64>().ok().map(|value| self.numeric_relation(key, value));
        let field = self.fields.get_mut(&key).ok_or("The field is no longer available")?;
        if field.raw == raw {
            return Ok(false);
        }

        match field.rule {
            Rule::Text { required } => {
                field.value = Value::Text(raw.clone());
                field.error = (required && raw.trim().is_empty()).then(|| "This field is required".into());
            }

            Rule::Number { min, max, .. } => match raw.trim().parse::<f64>() {
                Ok(value) if value.is_finite() && (min..=max).contains(&value) => match relation.unwrap_or(Ok(())) {
                    Ok(()) => {
                        field.value = Value::Number(value);
                        field.error = None;
                    }

                    Err(error) => field.error = Some(error),
                },
                _ => field.error = Some(format!("Enter a finite value from {min} to {max}")),
            },
            _ => return Err("The field does not accept text".into()),
        }

        field.raw = raw;
        let mut undo = vec![(key, before)];
        for (key, before, after) in offsets {
            self.fields.insert(key, after);
            undo.push((key, before));
        }

        let field = &self.fields[&key];
        if field.group != Group::Session {
            self.undo.push_back(undo);
            while self.undo.len() > 32 {
                self.undo.pop_front();
            }
        }

        self.changed();
        Ok(true)
    }

    pub fn set_value(&mut self, key: FieldKey, value: Value) -> Result<bool, String> {
        let offsets = self.offset_unit_updates(key, &value)?;
        if let Value::Number(number) = value {
            self.numeric_relation(key, number)?;
        }

        let before = self.fields.get(&key).ok_or("The field is no longer available")?.clone();
        let field = self.fields.get_mut(&key).ok_or("The field is no longer available")?;
        match (&field.rule, &value) {
            (Rule::Number { min, max, .. }, Value::Number(value)) if value.is_finite() && (*min..=*max).contains(value) => {}
            (Rule::Flag, Value::Flag(_)) => {}
            (Rule::Choice(count), Value::Choice(index)) if index < count => {}
            _ => return Err("The value is outside the field's admitted type or range".into()),
        }

        if field.value == value && field.error.is_none() {
            return Ok(false);
        }

        if let (Value::Number(value), Rule::Number { decimals, .. }) = (&value, &field.rule) {
            field.raw = format!("{value:.decimals$}");
        }

        field.value = value;
        field.error = None;
        let group = field.group;
        if group == Group::Session {
            field.committed = field.value.clone();
        } else {
            let mut undo = vec![(key, before)];
            for (key, before, after) in offsets {
                self.fields.insert(key, after);
                undo.push((key, before));
            }

            self.undo.push_back(undo);
            while self.undo.len() > 32 {
                self.undo.pop_front();
            }
        }

        self.changed();
        Ok(true)
    }

    fn numeric_relation(&self, key: FieldKey, value: f64) -> Result<(), String> {
        for (low, high) in [("limits.min", "limits.max"), ("rows.low", "rows.high"), ("density.low", "density.high")] {
            if key == FieldKey(low) && self.fields.get(&FieldKey(high)).is_some_and(|field| value >= field.value.number()) {
                return Err("The lower limit must be below the upper limit".into());
            }

            if key == FieldKey(high) && self.fields.get(&FieldKey(low)).is_some_and(|field| value <= field.value.number()) {
                return Err("The upper limit must be above the lower limit".into());
            }
        }

        Ok(())
    }

    pub fn pressure_range(&mut self, low: f32, high: f32) -> Result<(), String> {
        if !low.is_finite() || !high.is_finite() || low < 0.0 || high > 100.0 || low >= high {
            return Err("Choose an ordered pressure range within 0–100 bar".into());
        }

        let keys = [FieldKey("limits.min"), FieldKey("limits.max")];
        let before: Vec<_> = keys
            .iter()
            .map(|key| {
                self.fields
                    .get(key)
                    .cloned()
                    .map(|field| (*key, field))
                    .ok_or_else(|| "The pressure range is no longer mounted".to_owned())
            })
            .collect::<Result<_, _>>()?;
        if before[0].1.value.number() == low as f64 && before[1].1.value.number() == high as f64 {
            return Ok(());
        }

        self.undo.push_back(before);
        for (key, value) in [(FieldKey("limits.min"), low), (FieldKey("limits.max"), high)] {
            let field = self.fields.get_mut(&key).expect("both pressure endpoints admitted");
            field.value = Value::Number(value as f64);
            field.raw = format!("{value:.1}");
            field.error = None;
        }

        while self.undo.len() > 32 {
            self.undo.pop_front();
        }

        self.changed();
        Ok(())
    }

    pub fn undo_draft(&mut self) -> Result<(), String> {
        let Some(entries) = self.undo.back() else {
            return Err("There is no draft edit to undo".into());
        };
        if entries
            .iter()
            .any(|(key, before)| self.fields.get(key).is_none_or(|current| current.committed != before.committed))
        {
            return Err("An applied change is outside draft undo".into());
        }

        for (key, before) in self.undo.pop_back().expect("checked draft history") {
            self.fields.insert(key, before);
        }

        self.changed();
        Ok(())
    }

    pub fn test_gateway(&mut self) {
        let text = self.fields[&FieldKey("validation.gateway")].raw.clone();
        let valid = text.parse::<std::net::IpAddr>().is_ok();
        self.gateway_check = Some((text, valid));
        self.changed();
    }

    pub fn pending(&self, group: Group) -> usize {
        self.fields.values().filter(|field| field.group == group && field.dirty()).count()
    }

    pub fn apply_group(&mut self, group: Group) -> Result<usize, String> {
        for field in self.fields.values().filter(|field| field.group == group) {
            field.validate()?;
        }

        if group == Group::Plan {
            let weights: Vec<_> = ["beam.weight.1", "beam.weight.2", "beam.weight.3", "beam.weight.4"]
                .into_iter()
                .filter_map(|key| self.fields.get(&FieldKey(key)))
                .collect();
            if weights.len() == 4 && (weights.iter().map(|field| field.value.number()).sum::<f64>() - 100.0).abs() > 0.01 {
                return Err("The four sample beam weights must total 100 %".into());
            }
        }

        let count = self.pending(group);
        for field in self.fields.values_mut().filter(|field| field.group == group) {
            field.committed = field.value.clone();
            field.committed_raw = field.raw.clone();
        }

        if count > 0 {
            self.log("Form", &format!("Applied {count} local changes"));
        }

        Ok(count)
    }

    pub fn load_template(&mut self, group: Group) {
        let before: Vec<_> = self
            .fields
            .iter()
            .filter(|(_, field)| field.group == group && (field.value != field.initial || field.raw != field.initial_raw))
            .map(|(key, field)| (*key, field.clone()))
            .collect();
        if before.is_empty() {
            return;
        }

        self.undo.push_back(before);
        while self.undo.len() > 32 {
            self.undo.pop_front();
        }

        for field in self.fields.values_mut().filter(|field| field.group == group) {
            field.value = field.initial.clone();
            field.raw = field.initial_raw.clone();
            field.error = None;
        }

        self.changed();
    }

    pub fn revert_group(&mut self, group: Group) {
        for field in self.fields.values_mut().filter(|field| field.group == group) {
            field.value = field.committed.clone();
            field.raw = field.committed_raw.clone();
            field.error = None;
        }

        self.changed();
    }

    pub fn visible_points(&self) -> Vec<PointId> {
        let query = self.point_search.trim().to_lowercase();
        self.points
            .iter()
            .filter(|point| match self.point_filter {
                Filter::All => true,
                Filter::Alarms => point.alarm(),
                Filter::Edited => !point.draft.is_empty() || self.inspector.dirty(point.id),
            })
            .filter(|point| query.is_empty() || point.tag.to_lowercase().contains(&query) || point.description.to_lowercase().contains(&query))
            .map(|point| point.id)
            .collect()
    }

    pub fn edit_point(&mut self, id: PointId, field: PointField, value: Edit) -> Result<bool, String> {
        let changed = self
            .points
            .iter_mut()
            .find(|point| point.id == id)
            .ok_or("This point was removed")?
            .stage(field, value)?;
        if changed {
            self.inspector.raw.remove(&(id, InspectorProperty::Point(field)));
            self.data_changed();
        }

        Ok(changed)
    }

    pub fn select_point(&mut self, id: Option<PointId>) -> Result<(), String> {
        // Refuse a retired subject before publishing a different selection.
        if id.is_some_and(|id| self.point(id).is_none()) {
            return Err("This point was removed".into());
        }

        if self.selected_point != id {
            self.selected_point = id;
            self.data_changed();
        }

        Ok(())
    }

    pub fn add_point(&mut self, duplicate: bool) -> Result<PointId, String> {
        let id = PointId(self.next_point);
        let mut point = if duplicate {
            self.selected_point.and_then(|id| self.point(id)).ok_or("Select a point to duplicate")?.clone()
        } else {
            points::blank(id)
        };
        self.next_point += 1;
        point.id = id;
        point.tag = format!("SP-{:04}", id.0 + 3000);
        point.description = if duplicate { format!("{} copy", point.description) } else { "New local point".into() };
        point.draft.clear();
        let tag = point.tag.clone();
        self.points.push(point);
        self.selected_point = Some(id);
        self.data_changed();
        self.log("Points", &format!("{} {tag}", if duplicate { "Duplicated into" } else { "Added" }));
        Ok(id)
    }

    pub fn remove_point(&mut self, id: PointId) -> Result<(), String> {
        let index = self.points.iter().position(|point| point.id == id).ok_or("This point was already removed")?;
        let removed = self.points.remove(index);
        self.inspector.remove(id);
        if self.selected_point == Some(id) {
            self.selected_point = self.points.get(index.min(self.points.len().saturating_sub(1))).map(|point| point.id);
        }

        self.log("Points", &format!("Removed {}", removed.tag));
        self.data_changed();
        Ok(())
    }

    pub fn apply_points(&mut self) -> Result<usize, String> {
        // Qualify every retained input before publishing any staged or committed value.
        let mut candidate = self.clone();
        candidate.stage_numeric_inputs()?;
        let count = self.pending_points();
        candidate.apply_staged_points()?;
        *self = candidate;
        Ok(count)
    }

    fn apply_staged_points(&mut self) -> Result<usize, String> {
        self.inspector.validate()?;
        for point in &self.points {
            point.validate()?;
        }

        let count = self.pending_points();
        for point in &mut self.points {
            if !point.draft.is_empty() {
                point.apply();
            }
        }

        self.inspector.apply();
        if count > 0 {
            self.log("Points", &format!("Applied {count} edited points"));
            self.data_changed();
        }

        Ok(count)
    }

    pub fn revert_points(&mut self) {
        self.inspector.revert();
        for point in &mut self.points {
            point.draft.clear();
            point.revision += 1;
        }

        self.data_changed();
    }

    pub fn pending_points(&self) -> usize {
        self.points
            .iter()
            .filter(|point| !point.draft.is_empty() || self.inspector.dirty(point.id))
            .count()
    }

    pub fn acknowledge(&mut self) -> bool {
        let Some(point) = self.points.iter_mut().find(|point| point.id == PointId(4)) else {
            return false;
        };
        if !point.alarm() || point.acknowledged {
            return false;
        }

        point.acknowledged = true;
        self.log("TI-2102B", "Bearing temperature high acknowledged by Operator 1");
        self.data_changed();
        true
    }

    pub fn acknowledge_all(&mut self) -> usize {
        let tags: Vec<_> = self
            .points
            .iter_mut()
            .filter(|point| point.alarm() && !point.acknowledged)
            .map(|point| {
                point.acknowledged = true;
                point.tag.clone()
            })
            .collect();
        for tag in &tags {
            self.log(tag, "Local alarm acknowledged by Operator 1");
        }

        if !tags.is_empty() {
            self.data_changed();
        }

        tags.len()
    }

    pub fn confirm_setpoint(&mut self) -> Result<(), String> {
        if !self.fields[&FieldKey("setpoint.approved")].value.flag() {
            return Err("Review the simulated change before applying".into());
        }

        for field in self.fields.values().filter(|field| field.group == Group::Setpoint) {
            field.validate()?;
        }

        let target = self.fields[&FieldKey("setpoint.target")].value.number();
        self.apply_group(Group::Setpoint)?;
        self.compressor_target = target;
        self.log("PIC-2041", &format!("Applied simulated setpoint {target:.1} bar"));
        Ok(())
    }

    pub fn tick(&mut self, elapsed: f64) -> bool {
        if !self.telemetry_visible() || !self.telemetry.tick(elapsed) {
            return false;
        }

        let last = self.telemetry.samples.back().unwrap().values;
        for point in &mut self.points {
            if !point.draft.contains_key(&PointField::Value) {
                point.value = if let Some(channel) = CHANNEL_POINTS.iter().position(|id| *id == point.id) {
                    last[channel]
                } else {
                    let noise = telemetry::irregular(self.telemetry.elapsed, point.id.0 + 100) - telemetry::irregular(0.0, point.id.0 + 100);
                    point.signal_origin + noise * point.signal_span * 0.025
                };
            }
        }

        self.data_changed();
        true
    }

    pub fn point_history(&self, point: &Point) -> Vec<(f64, f64)> {
        let channel = CHANNEL_POINTS.iter().position(|id| *id == point.id);
        self.telemetry
            .window(1800.0)
            .into_iter()
            .map(|sample| {
                let value = if let Some(channel) = channel {
                    sample.values[channel]
                } else {
                    let noise =
                        telemetry::irregular(self.telemetry.relative_seconds(sample.seconds), point.id.0 + 100) - telemetry::irregular(0.0, point.id.0 + 100);
                    point.signal_origin + noise * point.signal_span * 0.025
                };
                (sample.seconds, value)
            })
            .collect()
    }

    pub fn telemetry_visible(&self) -> bool {
        self.page == Page::Console
            || (self.page == Page::Anatomy && self.fields.get(&FieldKey("workbench.tab")).is_some_and(|field| field.value == Value::Choice(2)))
    }

    /// Ordered sample readings for the selected equipment, independent of captions.
    pub fn asset_readings(&self) -> [f64; 14] {
        self.asset_readings_at(self.selected_asset)
    }

    pub fn asset_readings_at(&self, asset: usize) -> [f64; 14] {
        let profiles = [
            [12.1, 61.2, 5.06, 382.0, 20.0, 5.94, 81.8, 1420.0, 76.2, 72.1, 2.12, 1.98, 4.7, 6.4],
            [12.4, 64.3, 5.19, 408.0, 31.2, 6.82, 81.3, 1385.0, 86.4, 78.2, 2.84, 2.51, 2.38, 6.85],
            [11.8, 60.8, 5.15, 375.0, 18.0, 5.80, 80.9, 1410.0, 73.8, 71.4, 2.05, 1.89, 4.6, 6.2],
        ];
        let mut values = profiles[asset % profiles.len()];
        values[7] = [1420.0, 1385.0, 1410.0, 0.0, 1398.0, 1377.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0][asset];
        if asset == 1 {
            for (slot, id) in [(0, 1), (1, 2), (3, 6), (4, 7), (8, 4), (9, 3), (10, 8), (11, 9), (12, 11), (13, 10)] {
                if let Some(point) = self.point(PointId(id)) {
                    values[slot] = point.value;
                }
            }
        }

        if !self.assets[asset].running {
            values[7] = 0.0;
            values[3] = 0.0;
        }

        values
    }

    pub fn asset_summary(&self, asset: usize) -> String {
        match asset {
            0..=5 => format!("{:.0} rpm", self.asset_readings_at(asset)[7]),
            6 => if self.assets[asset].running { "Run" } else { "Stop" }.into(),
            7 => if self.assets[asset].running { "Run" } else { "Stby" }.into(),
            8 => "38.1 °C".into(),
            9 => "71.5 %".into(),
            10 => "12.4 bar".into(),
            _ => "6.85 bar".into(),
        }
    }

    pub fn asset_alarm(&self) -> Option<&Point> {
        (self.selected_asset == 1)
            .then(|| self.point(PointId(4)))
            .flatten()
            .filter(|point| point.alarm())
    }

    pub fn log(&mut self, source: &str, message: &str) {
        let seconds = self.telemetry.samples.back().map_or(12 * 3600 + 55 * 60, |sample| sample.seconds as u32);
        self.events.push_front(Event {
            id: self.next_event,
            seconds,
            source: source.into(),
            message: message.into(),
        });
        self.next_event += 1;
        while self.events.len() > 128 {
            self.events.pop_back();
        }

        self.error = None;
        self.changed();
    }
}

#[cfg(test)]
mod tests;
