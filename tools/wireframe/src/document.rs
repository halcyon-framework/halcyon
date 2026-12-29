//! The versioned authored tree and the typed editing vocabulary.

mod history;
mod validation;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::catalog::{CatalogEntry, Direction, Field, SlotName, WidgetKind, WidgetPatch, WidgetSpec};

pub use history::Document;
pub(crate) use history::{Edit, Position, Prepared};

/// The only supported snapshot version.
pub const DESIGN_VERSION: u32 = 1;
/// The only content slot on an ordinary single-list widget.
pub const CONTENT: &str = "content";
/// The permanent root key.
pub const ROOT: &str = "root";

/// Limits shared by the library, user interface and local protocol.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Limits {
    pub design_bytes: usize,
    pub line_bytes:   usize,
    pub nodes:        usize,
    pub depth:        usize,
    pub key_bytes:    usize,
    pub text_bytes:   usize,
    pub entries:      usize,
    pub history:      usize,
}

/// Bounds include the root and apply to authored data, independent of preview state.
pub const LIMITS: Limits = Limits {
    design_bytes: 256 * 1024,
    line_bytes:   272 * 1024,
    nodes:        192,
    depth:        16,
    key_bytes:    64,
    text_bytes:   4096,
    entries:      64,
    history:      24,
};

/// An authored identity validated when a design or command is admitted.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct Key(pub String);

impl Key {
    /// Borrow the stable identifier as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Key {
    fn from(value: &str) -> Self {
        Self(value.into())
    }
}

impl From<String> for Key {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl std::fmt::Display for Key {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(out)
    }
}

fn default_slot() -> SlotName {
    CONTENT.into()
}

/// A list belonging to one authored parent, independently of other slots.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    pub parent: Key,
    #[serde(default = "default_slot")]
    pub slot:   SlotName,
}

impl Slot {
    /// Address a named list within its owner.
    pub fn new(parent: impl Into<Key>, slot: impl Into<SlotName>) -> Self {
        Self {
            parent: parent.into(),
            slot:   slot.into(),
        }
    }

    /// Address the ordinary content list.
    pub fn content(parent: impl Into<Key>) -> Self {
        Self::new(parent, CONTENT)
    }

    /// Address a zero-based sibling gap.
    pub fn at(self, gap: usize) -> Location {
        Location {
            parent: self.parent,
            slot:   self.slot,
            gap:    Some(gap),
        }
    }

    /// Address the last gap in this list.
    pub fn append(self) -> Location {
        Location {
            parent: self.parent,
            slot:   self.slot,
            gap:    None,
        }
    }
}

/// A sibling gap in a named list. The gap for a move excludes the moving key.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Location {
    pub parent: Key,
    #[serde(default = "default_slot")]
    pub slot:   SlotName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap:    Option<usize>,
}

impl Location {
    pub(crate) fn address(&self) -> Slot {
        Slot::new(self.parent.clone(), self.slot.clone())
    }
}

/// Flex weights and basis in logical pixels.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Placement {
    pub grow:   f32,
    pub shrink: f32,
    pub basis:  f32,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            grow:   0.0,
            shrink: 1.0,
            basis:  0.0,
        }
    }
}

impl Placement {
    /// Effective initial placement of an omitted layout record.
    pub fn for_kind(kind: WidgetKind) -> Self {
        Self {
            grow: if kind == WidgetKind::FlexSpacer { 1.0 } else { 0.0 },
            ..Self::default()
        }
    }
}

/// Explicit changes to the complete child placement value.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlacementPatch {
    #[serde(skip_serializing_if = "Field::is_keep")]
    pub grow:   Field<f32>,
    #[serde(skip_serializing_if = "Field::is_keep")]
    pub shrink: Field<f32>,
    #[serde(skip_serializing_if = "Field::is_keep")]
    pub basis:  Field<f32>,
}

impl PlacementPatch {
    pub(crate) fn apply(self, target: &mut Placement) {
        self.grow.apply(&mut target.grow);
        self.shrink.apply(&mut target.shrink);
        self.basis.apply(&mut target.basis);
    }
}

/// One authored widget and its ordinary child lists. Runtime data lives elsewhere.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub key:    Key,
    pub widget: WidgetSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flex:   Option<Placement>,
    #[serde(default, deserialize_with = "read_slots", skip_serializing_if = "BTreeMap::is_empty")]
    pub slots:  BTreeMap<SlotName, Vec<Node>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint:   Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note:   Option<String>,
}

impl Node {
    /// Make a detached authored node. The document validates it on admission.
    pub fn new(key: impl Into<Key>, widget: WidgetSpec) -> Self {
        Self {
            key: key.into(),
            widget,
            flex: None,
            slots: BTreeMap::new(),
            hint: None,
            note: None,
        }
    }

    /// Attach children to a named authored list before admission.
    pub fn with_slot(mut self, slot: impl Into<SlotName>, children: Vec<Node>) -> Self {
        self.slots.insert(slot.into(), children);
        self
    }

    /// Effective child placement, including the kind's default.
    pub fn placement(&self) -> Placement {
        self.flex.unwrap_or_else(|| Placement::for_kind(self.widget.kind()))
    }

    /// The editable slots of this kind in presentation order.
    pub fn slot_names(&self) -> Vec<&str> {
        match &self.widget {
            WidgetSpec::TabLayout(config) => config.panels.iter().map(|panel| panel.key.as_str()).collect(),
            WidgetSpec::SplitLayout(_) => vec!["first", "second"],
            WidgetSpec::Flex(_)
            | WidgetSpec::Container(_)
            | WidgetSpec::GroupBox(_)
            | WidgetSpec::Card(_)
            | WidgetSpec::ScrollArea(_)
            | WidgetSpec::FormSection(_)
            | WidgetSpec::WindowRegion(_) => vec![CONTENT],
            _ => Vec::new(),
        }
    }

    /// Read one slot's authored children. A declared empty slot has no entries.
    pub fn children(&self, slot: &str) -> &[Self] {
        self.slots.get(slot).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn find(&self, key: &Key) -> Option<&Self> {
        if &self.key == key {
            return Some(self);
        }

        self.slots.values().flatten().find_map(|child| child.find(key))
    }

    pub(crate) fn find_mut(&mut self, key: &Key) -> Option<&mut Self> {
        if &self.key == key {
            return Some(self);
        }

        self.slots.values_mut().flatten().find_map(|child| child.find_mut(key))
    }
}

fn read_slots<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<SlotName, Vec<Node>>, D::Error> {
    struct Slots;

    impl<'de> serde::de::Visitor<'de> for Slots {
        type Value = BTreeMap<SlotName, Vec<Node>>;

        fn expecting(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            out.write_str("a map of distinct slot names to ordered child lists")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut values: A) -> Result<Self::Value, A::Error> {
            let mut slots = BTreeMap::new();
            // SPEC-HAL-319A INV-319A-DOCUMENT: refuse repeated slot keys at
            // decode time, before the next list can replace accepted siblings.
            while let Some(name) = values.next_key::<SlotName>()? {
                match slots.entry(name) {
                    std::collections::btree_map::Entry::Vacant(slot) => {
                        slot.insert(values.next_value()?);
                    }
                    std::collections::btree_map::Entry::Occupied(slot) => {
                        return Err(serde::de::Error::custom(format!("duplicate slot {:?}", slot.key())));
                    }
                }
            }

            Ok(slots)
        }
    }

    deserializer.deserialize_map(Slots)
}

/// The save, load and Snapshot shape.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Design {
    pub version: u32,
    pub root:    Node,
}

impl Design {
    /// An empty permanent root with standard vertical Flex configuration.
    pub fn blank() -> Self {
        Self {
            version: DESIGN_VERSION,
            root:    Node::new(ROOT, WidgetKind::Flex.defaults()),
        }
    }

    /// Look up an authored node by key.
    pub fn node(&self, key: &Key) -> Option<&Node> {
        self.root.find(key)
    }

    /// Read a declared slot without manufacturing an empty list in the document.
    pub fn children(&self, slot: &Slot) -> Result<&[Node], DesignError> {
        let parent = self
            .node(&slot.parent)
            .ok_or_else(|| DesignError::new(&slot.parent, "key", "parent does not exist"))?;
        if !parent.slot_names().contains(&slot.slot.as_str()) {
            return Err(DesignError::new(&slot.parent, "slot", format!("unknown content slot {:?}", slot.slot)));
        }

        Ok(parent.children(&slot.slot))
    }

    /// The current position of a mounted design entry, excluding the permanent root.
    pub fn location(&self, key: &Key) -> Option<Location> {
        fn find(parent: &Node, key: &Key) -> Option<Location> {
            for (slot, children) in &parent.slots {
                for (gap, child) in children.iter().enumerate() {
                    if &child.key == key {
                        return Some(Slot::new(parent.key.clone(), slot.clone()).at(gap));
                    }
                    if let Some(position) = find(child, key) {
                        return Some(position);
                    }
                }
            }

            None
        }

        find(&self.root, key)
    }

    /// Enumerate current keys, slots and sibling order without runtime identities.
    pub fn hierarchy(&self) -> Vec<HierarchyEntry> {
        fn enumerate(node: &Node, location: Option<Location>, depth: usize, entries: &mut Vec<HierarchyEntry>) {
            entries.push(HierarchyEntry {
                key: node.key.clone(),
                kind: node.widget.kind(),
                location,
                depth,
            });

            for slot in node.slot_names() {
                for (index, child) in node.children(slot).iter().enumerate() {
                    enumerate(child, Some(Slot::new(node.key.clone(), slot).at(index)), depth + 1, entries);
                }
            }
        }

        let mut entries = Vec::new();
        enumerate(&self.root, None, 0, &mut entries);

        entries
    }

    pub(crate) fn children_mut(&mut self, slot: &Slot) -> &mut Vec<Node> {
        self.root
            .find_mut(&slot.parent)
            .expect("validated parent")
            .slots
            .entry(slot.slot.clone())
            .or_default()
    }

    pub(crate) fn direction_is_permanent(&self) -> bool {
        matches!(&self.root.widget, WidgetSpec::Flex(flex) if flex.direction == Direction::Column)
    }
}

/// A depth-first hierarchy row. The location carries the exact ordinal and slot.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct HierarchyEntry {
    pub key:      Key,
    pub kind:     WidgetKind,
    pub location: Option<Location>,
    pub depth:    usize,
}

/// A candidate refusal with an actionable field and, when available, authored key.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, thiserror::Error)]
#[error("{field} on {key}: {reason}")]
pub struct DesignError {
    pub key:    Key,
    pub field:  String,
    pub reason: String,
}

impl DesignError {
    pub(crate) fn new(key: &Key, field: &str, reason: impl Into<String>) -> Self {
        Self {
            key:    key.clone(),
            field:  field.into(),
            reason: reason.into(),
        }
    }

    pub(crate) fn design(field: &str, reason: impl Into<String>) -> Self {
        Self::new(&Key::from(ROOT), field, reason)
    }
}

/// Every ordinary document operation, shared by Rust callers and stdin.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Catalog,
    Snapshot,
    Hierarchy,
    AddWidget {
        at:   Location,
        node: Node,
    },
    ConfigureWidget {
        key:        Key,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        properties: Option<WidgetPatch>,
        #[serde(default)]
        flex:       PlacementPatch,
    },
    MoveWidget {
        key: Key,
        to:  Location,
    },
    RemoveWidget {
        key: Key,
    },
    ClearChildren {
        from: Slot,
    },
    SetHint {
        key:  Key,
        hint: Option<String>,
    },
    Annotate {
        key:  Key,
        note: Option<String>,
    },
    Compose {
        design: Design,
    },
    Undo,
    Redo,
}

/// A completed document edit. A no-op keeps the history counts and result key.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Change {
    pub changed: bool,
    pub key:     Option<Key>,
    pub history: History,
}

/// Number of available inverse and forward edits at the current position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct History {
    pub undo: usize,
    pub redo: usize,
}

/// A query or a completed edit. Snapshot carries the exact loadable design.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Outcome {
    Catalog { entries: Vec<CatalogEntry>, limits: Limits },
    Snapshot { design: Design },
    Hierarchy { entries: Vec<HierarchyEntry> },
    Edited { change: Change },
}
