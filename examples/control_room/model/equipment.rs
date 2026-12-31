//! Stable equipment membership and its ordinary field-backed inclusion edits.

use super::{FieldKey, Group, Model, Rule, Value};

pub(in super::super) const ENTRIES: [(Option<usize>, u32, &str, Option<usize>); 22] = [
    (None, 0, "Unit 200 · Compression", None),
    (Some(0), 1, "Train A", None),
    (Some(1), 2, "K-2101 Booster", Some(0)),
    (Some(1), 2, "K-2102 Export", Some(1)),
    (Some(1), 2, "E-2110 Aftercooler", Some(8)),
    (Some(0), 1, "Train B", None),
    (Some(5), 2, "K-2201 Booster", Some(2)),
    (Some(5), 2, "K-2202 Export", Some(3)),
    (Some(0), 1, "Train C", None),
    (Some(8), 2, "K-2301 Booster", Some(4)),
    (Some(8), 2, "K-2302 Export", Some(5)),
    (None, 0, "Unit 300 · Separation", None),
    (Some(11), 1, "V-3001 Separator", Some(9)),
    (Some(11), 1, "V-3002 Buffer", Some(10)),
    (Some(11), 1, "V-3003 Receiver", Some(11)),
    (None, 0, "Unit 400 · Utilities", None),
    (Some(15), 1, "P-2150A Lube oil", Some(6)),
    (Some(15), 1, "P-2150B Standby", Some(7)),
    (None, 0, "Unit 500 · Metering", None),
    (Some(18), 1, "Meter proving", None),
    (None, 0, "Unit 600 · Flare", None),
    (Some(20), 1, "Flare header", None),
];

const KEYS: [FieldKey; ENTRIES.len()] = [
    FieldKey("equipment.unit200"),
    FieldKey("equipment.train_a"),
    FieldKey("equipment.k2101"),
    FieldKey("equipment.k2102"),
    FieldKey("equipment.e2110"),
    FieldKey("equipment.train_b"),
    FieldKey("equipment.k2201"),
    FieldKey("equipment.k2202"),
    FieldKey("equipment.train_c"),
    FieldKey("equipment.k2301"),
    FieldKey("equipment.k2302"),
    FieldKey("equipment.unit300"),
    FieldKey("equipment.v3001"),
    FieldKey("equipment.v3002"),
    FieldKey("equipment.v3003"),
    FieldKey("equipment.unit400"),
    FieldKey("equipment.p2150a"),
    FieldKey("equipment.p2150b"),
    FieldKey("equipment.unit500"),
    FieldKey("equipment.proving"),
    FieldKey("equipment.unit600"),
    FieldKey("equipment.flare"),
];

/// Authored group membership, independent of filtering, disclosure and selection.
pub(in super::super) const TRAIN_MEMBERS: [u64; 10] = [2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

fn key(row: u64) -> Option<FieldKey> {
    KEYS.get(usize::try_from(row.checked_sub(1)?).ok()?).copied()
}

/// A compact presentation change witness, never an inclusion authority.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) struct EquipmentSnapshot {
    included: [Option<bool>; ENTRIES.len()],
    running:  [Option<bool>; 8],
    rpm:      [Option<i64>; 6],
}

impl Model {
    pub(super) fn register_equipment(&mut self) {
        for (index, key) in KEYS.into_iter().enumerate() {
            let row = index as u64 + 1;
            // Other unit checks retain their immediate, independent behavior.
            let group = if TRAIN_MEMBERS.contains(&row) { Group::Anatomy } else { Group::Session };
            self.register(key, group, Value::Flag(matches!(row, 3 | 4)), Rule::Flag);
        }
    }

    pub fn equipment_included(&self, row: u64) -> Option<bool> {
        match &self.fields.get(&key(row)?)?.value {
            Value::Flag(value) => Some(*value),
            _ => None,
        }
    }

    pub fn set_equipment_included(&mut self, row: u64, included: bool) -> Result<bool, String> {
        self.set_value(key(row).ok_or("The equipment member is no longer available")?, Value::Flag(included))
    }

    pub fn equipment_summary(&self) -> (usize, usize) {
        let mut selected = 0;
        let mut total = 0;
        for row in TRAIN_MEMBERS {
            if let Some(included) = self.equipment_included(row) {
                total += 1;
                selected += usize::from(included);
            }
        }
        (selected, total)
    }

    pub fn set_equipment_group(&mut self, included: bool) -> Result<bool, String> {
        let mut before = Vec::new();
        for row in TRAIN_MEMBERS {
            let key = key(row).ok_or("The equipment membership changed")?;
            let field = self.fields.get(&key).ok_or("An equipment member is no longer available")?;
            if field.group != Group::Anatomy || field.rule != Rule::Flag || !matches!(field.value, Value::Flag(_)) {
                return Err("The equipment member is not an eligible inclusion".into());
            }
            if field.value != Value::Flag(included) || field.error.is_some() {
                before.push((key, field.clone()));
            }
        }
        if before.is_empty() {
            return Ok(false);
        }
        for (key, _) in &before {
            let field = self.fields.get_mut(key).expect("validated group membership");
            field.value = Value::Flag(included);
            field.error = None;
        }
        self.undo.push_back(before);
        while self.undo.len() > 32 {
            self.undo.pop_front();
        }
        self.changed();
        Ok(true)
    }

    pub fn equipment_snapshot(&self) -> EquipmentSnapshot {
        EquipmentSnapshot {
            included: std::array::from_fn(|index| self.equipment_included(index as u64 + 1)),
            running:  std::array::from_fn(|index| self.assets.get(index).map(|asset| asset.running)),
            rpm:      std::array::from_fn(|index| self.assets.get(index).map(|_| self.asset_readings_at(index)[7] as i64)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equipment_variant_bulk_has_one_undo_and_shared_member_authority() {
        let mut model = Model::new(super::super::Page::Anatomy);
        assert_eq!(model.equipment_summary(), (2, 10));
        let original: Vec<_> = (1..=22).map(|row| model.equipment_included(row)).collect();
        let revision = model.revision;
        let undo = model.undo.len();
        assert_eq!(model.set_equipment_group(true), Ok(true));
        assert_eq!(model.equipment_summary(), (10, 10));
        assert_eq!(model.revision, revision + 1);
        assert_eq!(model.undo.len(), undo + 1);
        assert_eq!(model.undo.back().unwrap().len(), 8);
        let revision = model.revision;
        assert_eq!(model.set_equipment_group(true), Ok(false));
        assert_eq!(model.revision, revision);
        assert_eq!(model.undo.len(), undo + 1);
        model.undo_draft().unwrap();
        assert_eq!((1..=22).map(|row| model.equipment_included(row)).collect::<Vec<_>>(), original);
        model.set_equipment_included(8, true).unwrap();
        assert_eq!(model.equipment_summary(), (3, 10));
        model.set_equipment_group(false).unwrap();
        assert_eq!(model.equipment_summary(), (0, 10));
        model.undo_draft().unwrap();
        assert_eq!(model.equipment_summary(), (3, 10));
        model.set_equipment_included(17, true).unwrap();
        model.revert_group(Group::Anatomy);
        assert_eq!(model.equipment_summary(), (2, 10));
        assert_eq!(model.equipment_included(17), Some(true), "other units remain independent");
        let snapshot = model.equipment_snapshot();
        model.set_equipment_group(true).unwrap();
        model.apply_group(Group::Anatomy).unwrap();
        model.set_equipment_group(false).unwrap();
        model.revert_group(Group::Anatomy);
        assert_eq!(model.equipment_summary(), (10, 10));
        assert!(snapshot != model.equipment_snapshot());
    }

    #[test]
    fn equipment_variant_refusal_is_atomic_and_unrelated_changes_are_quiet() {
        let mut model = Model::new(super::super::Page::Anatomy);
        let snapshot = model.equipment_snapshot();
        model.telemetry.paused = !model.telemetry.paused;
        model.selected_asset = 4;
        model.changed();
        assert!(snapshot == model.equipment_snapshot());
        model.fields.remove(&KEYS[10]);
        let before: Vec<_> = TRAIN_MEMBERS.into_iter().map(|row| model.equipment_included(row)).collect();
        let revision = model.revision;
        let undo = model.undo.len();
        assert!(model.set_equipment_group(true).is_err());
        assert_eq!(model.revision, revision);
        assert_eq!(model.undo.len(), undo);
        assert_eq!(TRAIN_MEMBERS.into_iter().map(|row| model.equipment_included(row)).collect::<Vec<_>>(), before);
        assert!(model.set_equipment_included(99, true).is_err());
    }
}
