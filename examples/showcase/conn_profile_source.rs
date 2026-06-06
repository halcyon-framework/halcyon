use std::collections::HashMap;

use halcyon::model::tabular::column::ColumnId;
use halcyon::widgets::property_editor_v2::{
    Cell, CellSource, PropertyDataSource, PropertyNode, PropertyNodeKind, PropertyValue,
    RowArchetype,
};

pub struct ConnProfileSource {
    nodes: Vec<PropertyNode>,
    cells: HashMap<(u64, ColumnId), Cell>,
    revision: u64,
    next_id: u64,
    value_col_id: ColumnId,
}

impl ConnProfileSource {
    pub fn new(value_col_id: ColumnId) -> Self {
        let mut s = Self {
            nodes: Vec::new(),
            cells: HashMap::new(),
            revision: 1,
            next_id: 1,
            value_col_id,
        };
        s.populate();
        s
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn add_section(&mut self, label: &str) -> u64 {
        let id = self.alloc_id();
        self.nodes.push(PropertyNode {
            node_id: id,
            label: label.into(),
            parent_id: None,
            kind: PropertyNodeKind::Section,
        });
        id
    }

    fn add_property(&mut self, label: &str, parent_id: Option<u64>, value: PropertyValue) -> u64 {
        let id = self.alloc_id();
        let editable = value.is_editable();
        self.nodes.push(PropertyNode {
            node_id: id,
            label: label.into(),
            parent_id,
            kind: PropertyNodeKind::Data,
        });
        self.cells
            .insert((id, self.value_col_id), Cell::new(value, editable));
        id
    }

    fn populate(&mut self) {
        let endpoint = self.add_section("Endpoint");
        self.add_property(
            "Host",
            Some(endpoint),
            PropertyValue::String("edge-router-07.ops.local".into()),
        );
        self.add_property(
            "Address",
            Some(endpoint),
            PropertyValue::String("10.42.18.77:9443".into()),
        );

        let session = self.add_section("Session");
        self.add_property(
            "Profile",
            Some(session),
            PropertyValue::Choice {
                selected: 0,
                options: vec![
                    "canary".into(),
                    "live".into(),
                    "replay".into(),
                    "locked".into(),
                ],
            },
        );
        self.add_property("Max inflight", Some(session), PropertyValue::Integer(128));
        self.add_property("Timeout (ms)", Some(session), PropertyValue::Integer(2500));
        self.add_property("Trace sample", Some(session), PropertyValue::Float(0.10));
        self.add_property(
            "Rollback on error",
            Some(session),
            PropertyValue::Bool(true),
        );
    }
}

impl CellSource for ConnProfileSource {
    fn cell(&self, row_id: u64, column_id: ColumnId) -> Option<Cell> {
        self.cells.get(&(row_id, column_id)).cloned()
    }

    fn row_archetype(&self, row_id: u64) -> RowArchetype {
        self.nodes
            .iter()
            .find(|n| n.node_id == row_id)
            .map_or(RowArchetype::Data, |n| match n.kind {
                PropertyNodeKind::Data => RowArchetype::Data,
                PropertyNodeKind::Section | PropertyNodeKind::SubSection => RowArchetype::Band,
            })
    }

    fn commit_cell(&mut self, row_id: u64, column_id: ColumnId, new_value: PropertyValue) -> bool {
        let editable = new_value.is_editable();
        self.cells
            .insert((row_id, column_id), Cell::new(new_value, editable));
        self.revision += 1;
        true
    }

    fn revision(&self) -> u64 {
        self.revision
    }
}

impl PropertyDataSource for ConnProfileSource {
    fn nodes(&self) -> Vec<PropertyNode> {
        self.nodes
            .iter()
            .map(|n| PropertyNode {
                node_id: n.node_id,
                label: n.label.clone(),
                parent_id: n.parent_id,
                kind: n.kind,
            })
            .collect()
    }
}
