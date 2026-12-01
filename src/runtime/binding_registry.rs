// ============================================================================
// SPEC-HAL-020C: Binding Registry — Layered Binding Tables
// ============================================================================

use crate::core::event::{BindingKey, KeyCode, Modifiers, PhysicalKeyCode};
use crate::runtime::actions::{ActionId, Shortcut};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;

// ============================================================================
// InputPattern
// ============================================================================

/// Normalized input pattern for binding lookup.
/// Canonical form: a logical or physical key and exact modifier flags.
/// This is the lookup key — one input pattern maps to at most one ActionId.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputPattern {
    pub key: BindingKey,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

impl InputPattern {
    pub fn from_key_modifiers(key: KeyCode, modifiers: Modifiers) -> Self {
        Self {
            key: key.into(),
            ctrl: modifiers.ctrl,
            alt: modifiers.alt,
            shift: modifiers.shift,
            meta: modifiers.meta,
        }
    }

    pub fn key_only(key: KeyCode) -> Self {
        Self {
            key: key.into(),
            ctrl: false,
            alt: false,
            shift: false,
            meta: false,
        }
    }

    fn is_supported(self) -> bool {
        !matches!(
            self.key,
            BindingKey::Logical(KeyCode::Unknown) | BindingKey::Physical(PhysicalKeyCode::Unknown)
        )
    }

    fn modifier_index(self) -> u8 {
        modifier_index(Modifiers {
            ctrl: self.ctrl,
            alt: self.alt,
            shift: self.shift,
            meta: self.meta,
        })
    }
}

fn modifier_index(modifiers: Modifiers) -> u8 {
    u8::from(modifiers.ctrl)
        | (u8::from(modifiers.alt) << 1)
        | (u8::from(modifiers.shift) << 2)
        | (u8::from(modifiers.meta) << 3)
}

impl From<&Shortcut> for InputPattern {
    fn from(shortcut: &Shortcut) -> Self {
        Self {
            key: shortcut.key,
            ctrl: shortcut.ctrl,
            alt: shortcut.alt,
            shift: shortcut.shift,
            meta: shortcut.meta,
        }
    }
}

impl InputPattern {
    pub fn from_physical_key_modifiers(
        key: PhysicalKeyCode,
        modifiers: Modifiers,
    ) -> Result<Self, crate::core::event::UnknownPhysicalKey> {
        Shortcut::from_physical_key_and_modifiers(key, modifiers)
            .map(|shortcut| Self::from(&shortcut))
    }
}

// ============================================================================
// BindingLayer
// ============================================================================

/// Named binding layer. Later layers override earlier layers (within same priority class).
/// INV-ACT-BIND-TBL-1: Later tables override earlier ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BindingLayer {
    /// Engine-level defaults (lowest precedence)
    System = 0,
    /// Application-level defaults
    App = 1,
    /// User configuration overrides
    User = 2,
    /// Temporary runtime overrides (mode switching, modal rebinding)
    Runtime = 3,
}

// ============================================================================
// BindingPriority
// ============================================================================

/// Priority class. Hard > Normal > Soft regardless of layer.
/// INV-ACT-BIND-PRI-1: Hard bindings override all others.
/// INV-ACT-BIND-PRI-2: Soft bindings cannot override Hard or Normal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BindingPriority {
    Soft = 0,
    Normal = 1,
    Hard = 2,
}

// ============================================================================
// Binding
// ============================================================================

/// A single binding entry.
#[derive(Debug, Clone, Copy)]
pub struct Binding {
    pub pattern: InputPattern,
    pub action_id: ActionId,
    pub layer: BindingLayer,
    pub priority: BindingPriority,
    /// Optional tag for batch removal (e.g., "navigation_mode", "capture_mode").
    /// Runtime layers use this to add/remove groups of bindings atomically.
    pub tag: Option<&'static str>,
}

/// A checked override assigns an action or explicitly masks the exact input pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BindingTarget {
    Action(ActionId),
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfiguredBinding {
    pub pattern: InputPattern,
    pub target: BindingTarget,
    pub layer: BindingLayer,
    pub priority: BindingPriority,
}

/// Portable authored overrides. Existing registrations and live tags are not persisted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BindingConfiguration {
    pub version: u32,
    pub entries: Vec<ConfiguredBinding>,
}

impl BindingConfiguration {
    pub const VERSION: u32 = 1;

    pub fn new(entries: Vec<ConfiguredBinding>) -> Self {
        Self {
            version: Self::VERSION,
            entries,
        }
    }
}

#[derive(Debug)]
pub enum BindingConfigurationError {
    InvalidJson(serde_json::Error),
    UnsupportedVersion(u32),
    UnsupportedKey { index: usize, pattern: InputPattern },
    HardPriority { index: usize },
    ProtectedPattern { index: usize, pattern: InputPattern },
    UnknownAction { index: usize, action: ActionId },
}

impl fmt::Display for BindingConfigurationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJson(error) => write!(f, "invalid binding configuration: {error}"),
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported binding configuration version {version}")
            }
            Self::UnsupportedKey { index, pattern } => write!(
                f,
                "binding {index} has an unsupported key: {:?}",
                pattern.key
            ),
            Self::HardPriority { index } => write!(f, "binding {index} cannot author a Hard entry"),
            Self::ProtectedPattern { index, pattern } => write!(
                f,
                "binding {index} conflicts with a Hard entry for {pattern:?}"
            ),
            Self::UnknownAction { index, action } => {
                write!(f, "binding {index} names undeclared action {}", action.0)
            }
        }
    }
}

impl std::error::Error for BindingConfigurationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidJson(error) => Some(error),
            _ => None,
        }
    }
}

/// A currently effective binding, after layer, priority and tombstone resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectiveBinding {
    pub pattern: InputPattern,
    pub action_id: ActionId,
    pub layer: BindingLayer,
    pub priority: BindingPriority,
    ordinal: usize,
}

impl EffectiveBinding {
    pub fn shortcut(self) -> Shortcut {
        Shortcut {
            key: self.pattern.key,
            ctrl: self.pattern.ctrl,
            alt: self.pattern.alt,
            shift: self.pattern.shift,
            meta: self.pattern.meta,
        }
    }

    fn precedence(self) -> (BindingPriority, BindingLayer, usize) {
        (self.priority, self.layer, self.ordinal)
    }
}

/// The winning assignment and an exact-pattern entry it masks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BindingConflict {
    pub winner: ConfiguredBinding,
    pub shadowed: ConfiguredBinding,
}

#[derive(Debug, Clone, Copy)]
struct BindingEntry {
    assignment: ConfiguredBinding,
    tag: Option<&'static str>,
    authored: bool,
}

#[derive(Debug, Clone, Copy)]
struct ResolvedBinding {
    assignment: ConfiguredBinding,
    ordinal: usize,
}

impl ResolvedBinding {
    fn effective(self) -> Option<EffectiveBinding> {
        let BindingTarget::Action(action_id) = self.assignment.target else {
            return None;
        };
        Some(EffectiveBinding {
            pattern: self.assignment.pattern,
            action_id,
            layer: self.assignment.layer,
            priority: self.assignment.priority,
            ordinal: self.ordinal,
        })
    }
}

#[derive(Debug, Clone, Default)]
struct ResolvedBindings {
    inputs: HashMap<InputPattern, ResolvedBinding>,
    actions: HashMap<ActionId, Vec<EffectiveBinding>>,
    physical_modifier_mask: u16,
}

impl ResolvedBindings {
    fn build(layers: &[Vec<BindingEntry>; 4]) -> Self {
        let mut table = Self::default();
        for layer in layers {
            for (ordinal, entry) in layer.iter().enumerate() {
                let assignment = entry.assignment;
                if assignment.pattern.is_supported()
                    && table
                        .inputs
                        .get(&assignment.pattern)
                        .is_none_or(|current| assignment.priority >= current.assignment.priority)
                {
                    table.inputs.insert(
                        assignment.pattern,
                        ResolvedBinding {
                            assignment,
                            ordinal,
                        },
                    );
                }
            }
        }
        for binding in table.inputs.values().filter_map(|entry| entry.effective()) {
            if matches!(binding.pattern.key, BindingKey::Physical(_)) {
                table.physical_modifier_mask |= 1 << binding.pattern.modifier_index();
            }
            table
                .actions
                .entry(binding.action_id)
                .or_default()
                .push(binding);
        }
        for bindings in table.actions.values_mut() {
            bindings.sort_unstable_by_key(|binding| {
                (
                    Reverse(binding.priority),
                    Reverse(binding.layer),
                    binding.ordinal,
                )
            });
        }
        table
    }
}

#[derive(Debug, Clone)]
pub struct BindingRegistry {
    layers: [Vec<BindingEntry>; 4],
    resolved: OnceLock<ResolvedBindings>,
    revision: u64,
}

impl BindingRegistry {
    pub fn new() -> Self {
        Self {
            layers: std::array::from_fn(|_| Vec::new()),
            resolved: OnceLock::new(),
            revision: 0,
        }
    }

    /// Add an existing application, system or component registration.
    pub fn add(&mut self, binding: Binding) {
        self.layers[binding.layer as usize].push(BindingEntry {
            assignment: ConfiguredBinding {
                pattern: binding.pattern,
                target: BindingTarget::Action(binding.action_id),
                layer: binding.layer,
                priority: binding.priority,
            },
            tag: binding.tag,
            authored: false,
        });
        self.invalidate();
    }

    /// Remove all registered bindings with the matching tag.
    /// This is the mechanism for runtime layer swapping.
    pub fn remove_by_tag(&mut self, tag: &str) {
        let mut changed = false;
        for layer in &mut self.layers {
            let before = layer.len();
            layer.retain(|entry| entry.tag != Some(tag));
            changed |= layer.len() != before;
        }
        if changed {
            self.invalidate();
        }
    }

    /// Clear the entire Runtime layer.
    pub fn remove_all_runtime(&mut self) {
        let layer = &mut self.layers[BindingLayer::Runtime as usize];
        if !layer.is_empty() {
            layer.clear();
            self.invalidate();
        }
    }

    /// Replace the authored entries atomically. `is_declared` checks the
    /// owning definition index for this table (application or scoped component).
    pub fn replace_configuration(
        &mut self,
        mut configuration: BindingConfiguration,
        mut is_declared: impl FnMut(ActionId) -> bool,
    ) -> Result<(), BindingConfigurationError> {
        if configuration.version != BindingConfiguration::VERSION {
            return Err(BindingConfigurationError::UnsupportedVersion(
                configuration.version,
            ));
        }
        for (index, entry) in configuration.entries.iter().enumerate() {
            self.validate_configured(*entry, index, &mut is_declared)?;
        }
        configuration.entries.sort_by_key(|entry| entry.layer);
        if self
            .authored_entries()
            .eq(configuration.entries.iter().copied())
        {
            return Ok(());
        }
        for layer in &mut self.layers {
            layer.retain(|entry| !entry.authored);
        }
        for assignment in configuration.entries {
            self.layers[assignment.layer as usize].push(BindingEntry {
                assignment,
                tag: None,
                authored: true,
            });
        }
        self.invalidate();
        Ok(())
    }

    pub fn configuration(&self) -> BindingConfiguration {
        BindingConfiguration::new(self.authored_entries().collect())
    }

    fn authored_entries(&self) -> impl Iterator<Item = ConfiguredBinding> + '_ {
        self.layers
            .iter()
            .flatten()
            .filter(|entry| entry.authored)
            .map(|entry| entry.assignment)
    }

    pub fn configuration_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&self.configuration())
    }

    pub fn load_configuration_json(
        &mut self,
        source: &str,
        is_declared: impl FnMut(ActionId) -> bool,
    ) -> Result<(), BindingConfigurationError> {
        let configuration =
            serde_json::from_str(source).map_err(BindingConfigurationError::InvalidJson)?;
        self.replace_configuration(configuration, is_declared)
    }

    /// Set a checked authored assignment in its existing layer.
    /// Use `BindingTarget::Remove` to mask lower-priority or lower-layer entries.
    pub fn set_override(
        &mut self,
        assignment: ConfiguredBinding,
        mut is_declared: impl FnMut(ActionId) -> bool,
    ) -> Result<(), BindingConfigurationError> {
        self.validate_configured(assignment, 0, &mut is_declared)?;
        let layer = &mut self.layers[assignment.layer as usize];
        let matching = |entry: &BindingEntry| entry.assignment.pattern == assignment.pattern;
        if layer
            .iter()
            .rfind(|entry| matching(entry))
            .is_some_and(|entry| entry.authored && entry.assignment == assignment)
            && layer
                .iter()
                .filter(|entry| entry.authored && matching(entry))
                .count()
                == 1
        {
            return Ok(());
        }
        layer.retain(|entry| !entry.authored || !matching(entry));
        layer.push(BindingEntry {
            assignment,
            tag: None,
            authored: true,
        });
        self.invalidate();
        Ok(())
    }

    /// Remove an authored assignment itself, revealing applicable lower entries.
    pub fn clear_override(&mut self, layer: BindingLayer, pattern: &InputPattern) -> bool {
        let entries = &mut self.layers[layer as usize];
        let before = entries.len();
        entries.retain(|entry| !entry.authored || entry.assignment.pattern != *pattern);
        let changed = entries.len() != before;
        if changed {
            self.invalidate();
        }
        changed
    }

    fn validate_configured(
        &self,
        assignment: ConfiguredBinding,
        index: usize,
        is_declared: &mut impl FnMut(ActionId) -> bool,
    ) -> Result<(), BindingConfigurationError> {
        let pattern = assignment.pattern;
        if !pattern.is_supported() {
            return Err(BindingConfigurationError::UnsupportedKey { index, pattern });
        }
        if assignment.priority == BindingPriority::Hard {
            return Err(BindingConfigurationError::HardPriority { index });
        }
        if self.layers.iter().flatten().any(|entry| {
            entry.assignment.pattern == pattern
                && entry.assignment.priority == BindingPriority::Hard
        }) {
            return Err(BindingConfigurationError::ProtectedPattern { index, pattern });
        }
        if let BindingTarget::Action(action) = assignment.target
            && !is_declared(action)
        {
            return Err(BindingConfigurationError::UnknownAction { index, action });
        }
        Ok(())
    }

    fn invalidate(&mut self) {
        self.resolved.take();
        self.revision = self.revision.wrapping_add(1);
    }

    fn table(&self) -> &ResolvedBindings {
        self.resolved
            .get_or_init(|| ResolvedBindings::build(&self.layers))
    }

    /// Materialize the coherent effective lookup and display projections, if dirty.
    pub fn resolve(&self) {
        self.table();
    }

    pub fn effective_revision(&self) -> u64 {
        self.resolve();
        self.revision
    }

    /// O(1) settled lookup. A tombstone or unsupported key has no action.
    pub fn lookup(&self, pattern: &InputPattern) -> Option<ActionId> {
        self.lookup_binding(pattern)
            .map(|binding| binding.action_id)
    }

    pub fn lookup_binding(&self, pattern: &InputPattern) -> Option<EffectiveBinding> {
        self.table().inputs.get(pattern)?.effective()
    }

    /// Resolve logical and physical candidates once, with the ordinary precedence.
    pub fn lookup_key(
        &self,
        logical: KeyCode,
        physical: PhysicalKeyCode,
        modifiers: Modifiers,
    ) -> Option<ActionId> {
        self.lookup_key_binding(logical, physical, modifiers)
            .map(|binding| binding.action_id)
    }

    pub fn lookup_key_binding(
        &self,
        logical: KeyCode,
        physical: PhysicalKeyCode,
        modifiers: Modifiers,
    ) -> Option<EffectiveBinding> {
        let logical = self.lookup_binding(&InputPattern::from_key_modifiers(logical, modifiers));
        let physical = InputPattern::from_physical_key_modifiers(physical, modifiers)
            .ok()
            .and_then(|pattern| self.lookup_binding(&pattern));
        logical
            .into_iter()
            .chain(physical)
            .max_by_key(|binding| binding.precedence())
    }

    /// Effective bindings in display order: highest priority, latest layer,
    /// then earliest registration in that priority and layer.
    pub fn effective_bindings(&self, action: ActionId) -> &[EffectiveBinding] {
        self.table().actions.get(&action).map_or(&[], Vec::as_slice)
    }

    pub fn preferred_binding(&self, action: ActionId) -> Option<EffectiveBinding> {
        self.effective_bindings(action).first().copied()
    }

    /// Apply presentation-context eligibility without changing the matcher.
    pub fn preferred_binding_where(
        &self,
        action: ActionId,
        admits: impl FnMut(&EffectiveBinding) -> bool,
    ) -> Option<EffectiveBinding> {
        self.effective_bindings(action).iter().copied().find(admits)
    }

    /// A native host can refuse an equivalent when a physical candidate could
    /// compete with it under this modifier mask.
    pub fn has_effective_physical_binding(&self, modifiers: Modifiers) -> bool {
        self.table().physical_modifier_mask & (1 << modifier_index(modifiers)) != 0
    }

    /// Diagnose exact-pattern conflicts without scanning authored entries on lookup.
    pub fn conflicts(&self) -> impl Iterator<Item = BindingConflict> + '_ {
        let table = self.table();
        self.layers
            .iter()
            .flat_map(|layer| layer.iter().enumerate())
            .filter_map(move |(ordinal, entry)| {
                let winner = table.inputs.get(&entry.assignment.pattern)?;
                (winner.ordinal != ordinal || winner.assignment.layer != entry.assignment.layer)
                    .then_some(BindingConflict {
                        winner: winner.assignment,
                        shadowed: entry.assignment,
                    })
            })
    }

    /// Convenience check.
    pub fn has_binding(&self, pattern: &InputPattern) -> bool {
        self.lookup(pattern).is_some()
    }
}

impl Default for BindingRegistry {
    fn default() -> Self {
        Self::new()
    }
}
