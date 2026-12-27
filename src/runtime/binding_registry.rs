//! Layered key bindings, authored configuration and effective-match metadata.
//! The owned table settles priority, layer and removal-marker precedence. It supplies
//! binding candidates and presentation data; input admission and qualified action
//! execution remain separate. See [`BindingRegistry`] for mutation and lookup.

use crate::{
    core::event::{BindingKey, KeyCode, Modifiers, PhysicalKeyCode},
    runtime::actions::{ActionId, Shortcut},
};
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, collections::HashMap, fmt, sync::OnceLock};

/// Raw logical or physical key identity with four exact modifier requirements.
/// The pattern is the table's lookup key. Constructing it performs no normalization,
/// registration, observed-input admission or action execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputPattern {
    /// Logical or physical key identity; unsupported Unknown values cannot become effective.
    pub key: BindingKey,

    /// Exact Control requirement; `false` requires Control to be absent.
    pub ctrl: bool,

    /// Exact Alt requirement; `false` requires Alt to be absent.
    pub alt: bool,

    /// Exact Shift requirement; `false` requires Shift to be absent.
    pub shift: bool,

    /// Exact Meta requirement; `false` requires Meta to be absent.
    pub meta: bool,
}

impl InputPattern {
    /// Stores the supplied logical key and copies all modifier flags.
    /// The raw key, including Unknown, is stored without registration or validation here.
    pub fn from_key_modifiers(key: KeyCode, modifiers: Modifiers) -> Self {
        Self {
            key:   key.into(),
            ctrl:  modifiers.ctrl,
            alt:   modifiers.alt,
            shift: modifiers.shift,
            meta:  modifiers.meta,
        }
    }

    /// Stores a logical key with all four modifier requirements absent.
    pub fn key_only(key: KeyCode) -> Self {
        Self {
            key:   key.into(),
            ctrl:  false,
            alt:   false,
            shift: false,
            meta:  false,
        }
    }

    fn is_supported(self) -> bool {
        !matches!(self.key, BindingKey::Logical(KeyCode::Unknown) | BindingKey::Physical(PhysicalKeyCode::Unknown))
    }

    fn modifier_index(self) -> u8 {
        modifier_index(Modifiers {
            ctrl:  self.ctrl,
            alt:   self.alt,
            shift: self.shift,
            meta:  self.meta,
        })
    }
}

fn modifier_index(modifiers: Modifiers) -> u8 {
    u8::from(modifiers.ctrl) | (u8::from(modifiers.alt) << 1) | (u8::from(modifiers.shift) << 2) | (u8::from(modifiers.meta) << 3)
}

impl From<&Shortcut> for InputPattern {
    /// Copies a shortcut's exact key identity and four modifier flags.
    /// This conversion does not register or validate a binding.
    fn from(shortcut: &Shortcut) -> Self {
        Self {
            key:   shortcut.key,
            ctrl:  shortcut.ctrl,
            alt:   shortcut.alt,
            shift: shortcut.shift,
            meta:  shortcut.meta,
        }
    }
}

impl InputPattern {
    /// Constructs a physical pattern through the existing shortcut constructor.
    /// Returns `UnknownPhysicalKey` for an Unknown physical key. This generic conversion
    /// does not admit observed-response recording or promise OS input delivery.
    pub fn from_physical_key_modifiers(key: PhysicalKeyCode, modifiers: Modifiers) -> Result<Self, crate::core::event::UnknownPhysicalKey> {
        Shortcut::from_physical_key_and_modifiers(key, modifiers).map(|shortcut| Self::from(&shortcut))
    }
}

/// Named layer used after priority when resolving competing entries.
/// For equal priority, later layers override earlier layers: System, App, User, Runtime.
/// Layer membership alone does not grant action execution or override a higher priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BindingLayer {
    /// Lowest-precedence layer within a priority class, used for system defaults.
    System = 0,

    /// Application-default layer, above System within the same priority class.
    App = 1,

    /// User-configuration layer, above App within the same priority class.
    User = 2,

    /// Highest layer within a priority class, used for temporary runtime assignments.
    Runtime = 3,
}

/// Priority class compared before the binding layer.
/// Hard exceeds Normal and Soft regardless of layer. Checked authored configuration
/// refuses Hard entries; ordinary registrations retain their existing priority path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BindingPriority {
    /// Lowest priority class; cannot replace a Normal or Hard winner.
    Soft = 0,

    /// Ordinary priority class, above Soft and below Hard.
    Normal = 1,

    /// Highest priority class; unavailable to checked authored assignments.
    Hard = 2,
}

/// Ordinary system, application or component registration supplied to the table.
/// These raw values are distinct from checked authored configuration. Adding one does
/// not declare its action or qualify a command invocation.
#[derive(Debug, Clone, Copy)]
pub struct Binding {
    /// Exact input pattern offered for effective-table resolution.
    pub pattern: InputPattern,

    /// Assigned action ID; raw table registration does not validate its definition.
    pub action_id: ActionId,

    /// Layer containing this ordinary registration.
    pub layer: BindingLayer,

    /// Priority applied before layer precedence.
    pub priority: BindingPriority,

    /// Optional static group-removal tag, matched across all layers.
    /// This live registration metadata is not exported as authored configuration.
    pub tag: Option<&'static str>,
}

/// Stored action assignment or explicit removal marker for an authored entry.
/// Constructing a target does not validate or install it. A removal masks an exact
/// pattern only when it wins the existing priority and layer resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BindingTarget {
    /// Assigns the stored action ID; checked admission consults the supplied definition predicate.
    Action(ActionId),

    /// Masks a winning exact pattern without naming an action.
    /// Action declaration is not required, but key, priority and protected-pattern checks remain.
    Remove,
}

/// Portable authored assignment, separate from an ordinary live registration.
/// The fields are data until the registry's existing validation and installation path
/// accepts them; constructing or deserializing this record is not admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfiguredBinding {
    /// Exact input pattern to assign or mask.
    pub pattern: InputPattern,

    /// Stored action assignment or removal marker.
    pub target: BindingTarget,

    /// Layer in which the authored assignment will be installed after validation.
    pub layer: BindingLayer,

    /// Authored priority; checked admission refuses Hard.
    pub priority: BindingPriority,
}

/// Versioned authored overrides suitable for persistence.
/// Ordinary registrations, live tags and the resolved effective cache are excluded.
/// Construction and deserialization store data; registry admission validates it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BindingConfiguration {
    /// Configuration format version checked against [`Self::VERSION`] on admission.
    pub version: u32,

    /// Authored entries, stably grouped by layer when accepted by the registry.
    pub entries: Vec<ConfiguredBinding>,
}

impl BindingConfiguration {
    /// Only supported authored configuration format version, currently `1`.
    pub const VERSION: u32 = 1;

    /// Stores entries with the current format version without validating or installing them.
    pub fn new(entries: Vec<ConfiguredBinding>) -> Self {
        Self {
            version: Self::VERSION,
            entries,
        }
    }
}

/// Existing typed refusal from authored configuration parsing or admission.
/// Entry indices are zero-based; single-assignment validation reports index `0`.
/// A refusal leaves the registry's previous authored entries installed.
#[derive(Debug)]
pub enum BindingConfigurationError {
    /// The supplied JSON could not be decoded as the configuration format.
    InvalidJson(serde_json::Error),

    /// The supplied format version is not supported.
    UnsupportedVersion(u32),

    /// An authored entry contains an unsupported logical or physical key.
    UnsupportedKey {
        /// Zero-based entry index; validation of one override uses `0`.
        index: usize,

        /// Authored pattern containing the unsupported key.
        pattern: InputPattern,
    },

    /// An authored entry requests the reserved Hard priority class.
    HardPriority {
        /// Zero-based entry index; validation of one override uses `0`.
        index: usize,
    },

    /// An authored pattern conflicts with an existing Hard registration.
    ProtectedPattern {
        /// Zero-based entry index; validation of one override uses `0`.
        index: usize,

        /// Exact authored pattern protected by an existing Hard entry.
        pattern: InputPattern,
    },

    /// The supplied declaration predicate refuses an authored action ID.
    UnknownAction {
        /// Zero-based entry index; validation of one override uses `0`.
        index: usize,

        /// Named action ID refused by the supplied declaration predicate.
        action: ActionId,
    },
}

impl fmt::Display for BindingConfigurationError {
    /// Formats the existing parsing or entry-admission diagnostic and its stored details.
    /// The text is a human-readable diagnostic, not a configuration serialization format.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJson(error) => write!(f, "invalid binding configuration: {error}"),
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported binding configuration version {version}")
            }
            Self::UnsupportedKey { index, pattern } => write!(f, "binding {index} has an unsupported key: {:?}", pattern.key),
            Self::HardPriority { index } => write!(f, "binding {index} cannot author a Hard entry"),
            Self::ProtectedPattern { index, pattern } => write!(f, "binding {index} conflicts with a Hard entry for {pattern:?}"),
            Self::UnknownAction { index, action } => {
                write!(f, "binding {index} names undeclared action {}", action.0)
            }
        }
    }
}

impl std::error::Error for BindingConfigurationError {
    /// Borrows the original JSON error for `InvalidJson`; other refusals have no source.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidJson(error) => Some(error),
            _ => None,
        }
    }
}

/// Copied effective assignment after layer, priority and removal-marker resolution.
/// This is snapshot metadata. It neither keeps an assignment effective after mutation
/// nor grants command availability, subject qualification or execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectiveBinding {
    /// Exact effective input pattern at the time this value was obtained.
    pub pattern: InputPattern,

    /// Action ID selected by the effective table, without definition or context admission.
    pub action_id: ActionId,

    /// Layer of the selected assignment.
    pub layer: BindingLayer,

    /// Priority of the selected assignment.
    pub priority: BindingPriority,

    ordinal: usize,
}

impl EffectiveBinding {
    /// Copies this snapshot's pattern and modifier flags into a shortcut value.
    /// It does not consult or mutate the live registry.
    pub fn shortcut(self) -> Shortcut {
        Shortcut {
            key:   self.pattern.key,
            ctrl:  self.pattern.ctrl,
            alt:   self.pattern.alt,
            shift: self.pattern.shift,
            meta:  self.pattern.meta,
        }
    }

    fn precedence(self) -> (BindingPriority, BindingLayer, usize) {
        (self.priority, self.layer, self.ordinal)
    }
}

/// Diagnostic pair for a winning assignment and a shadowed exact-pattern entry.
/// Either record may be a removal marker. Reporting a conflict does not modify the
/// table, invoke an action or grant a shadowed entry input delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BindingConflict {
    /// Assignment currently winning resolution for the exact pattern.
    pub winner: ConfiguredBinding,

    /// Stored assignment hidden by that winner.
    pub shadowed: ConfiguredBinding,
}

#[derive(Debug, Clone, Copy)]
struct BindingEntry {
    assignment: ConfiguredBinding,
    tag:        Option<&'static str>,
    authored:   bool,
}

#[derive(Debug, Clone, Copy)]
struct ResolvedBinding {
    assignment: ConfiguredBinding,
    ordinal:    usize,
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
    inputs:                 HashMap<InputPattern, ResolvedBinding>,
    actions:                HashMap<ActionId, Vec<EffectiveBinding>>,
    physical_modifier_mask: u16,
}

impl ResolvedBindings {
    fn build(layers: &[Vec<BindingEntry>; 4]) -> Self {
        let mut table = Self::default();
        for layer in layers {
            for (ordinal, entry) in layer.iter().enumerate() {
                let assignment = entry.assignment;
                // SPEC-HAL-020C INV-ACT-BIND-PRI-1 and INV-ACT-BIND-PRI-2 compare priority before layer.
                if assignment.pattern.is_supported()
                    && table
                        .inputs
                        .get(&assignment.pattern)
                        .is_none_or(|current| assignment.priority >= current.assignment.priority)
                {
                    // SPEC-HAL-020C INV-ACT-BIND-TBL-1 lets the later table replace an earlier assignment at equal priority.
                    table.inputs.insert(assignment.pattern, ResolvedBinding { assignment, ordinal });
                }
            }
        }
        for binding in table.inputs.values().filter_map(|entry| entry.effective()) {
            if matches!(binding.pattern.key, BindingKey::Physical(_)) {
                table.physical_modifier_mask |= 1 << binding.pattern.modifier_index();
            }
            table.actions.entry(binding.action_id).or_default().push(binding);
        }
        for bindings in table.actions.values_mut() {
            bindings.sort_unstable_by_key(|binding| (Reverse(binding.priority), Reverse(binding.layer), binding.ordinal));
        }
        table
    }
}

/// Owner of layered ordinary registrations, authored overrides and their lazy effective cache.
/// Priority is resolved before layer, with the existing registration-order tie breaks.
/// The table produces matches and display metadata; input reservations, contextual
/// resolution and semantic execution remain with their existing owners.
#[derive(Debug, Clone)]
pub struct BindingRegistry {
    layers:   [Vec<BindingEntry>; 4],
    resolved: OnceLock<ResolvedBindings>,
    revision: u64,
}

impl BindingRegistry {
    /// Constructs empty layers and an unmaterialized effective cache with revision `0`.
    pub fn new() -> Self {
        Self {
            layers:   std::array::from_fn(|_| Vec::new()),
            resolved: OnceLock::new(),
            revision: 0,
        }
    }

    /// Appends an ordinary registration in its named layer and invalidates the cache.
    /// This raw registration path does not run authored-configuration validation. Unsupported
    /// keys may remain stored but do not become effective; action admission remains separate.
    pub fn add(&mut self, binding: Binding) {
        self.layers[binding.layer as usize].push(BindingEntry {
            assignment: ConfiguredBinding {
                pattern:  binding.pattern,
                target:   BindingTarget::Action(binding.action_id),
                layer:    binding.layer,
                priority: binding.priority,
            },
            tag:        binding.tag,
            authored:   false,
        });
        self.invalidate();
    }

    /// Removes every ordinary registration with the matching tag across all layers.
    /// The cache is invalidated only if entries were removed; authored untagged entries remain.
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

    /// Removes the entire Runtime layer, including ordinary and authored entries.
    /// Other layers are retained; an already empty Runtime layer is unchanged.
    pub fn remove_all_runtime(&mut self) {
        let layer = &mut self.layers[BindingLayer::Runtime as usize];

        if !layer.is_empty() {
            layer.clear();
            self.invalidate();
        }
    }

    /// Validates all supplied entries before replacing authored configuration.
    /// The version, supported keys, forbidden authored Hard priority, protected Hard patterns
    /// and named-action declaration predicate are checked first. Accepted entries are stably
    /// grouped by layer; equal normalized authored entries are a no-op. Ordinary registrations
    /// remain installed. Callback side effects remain the caller's responsibility.
    pub fn replace_configuration(
        &mut self,
        mut configuration: BindingConfiguration,
        mut is_declared: impl FnMut(ActionId) -> bool,
    ) -> Result<(), BindingConfigurationError> {
        if configuration.version != BindingConfiguration::VERSION {
            return Err(BindingConfigurationError::UnsupportedVersion(configuration.version));
        }

        for (index, entry) in configuration.entries.iter().enumerate() {
            self.validate_configured(*entry, index, &mut is_declared)?;
        }

        configuration.entries.sort_by_key(|entry| entry.layer);

        if self.authored_entries().eq(configuration.entries.iter().copied()) {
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

    /// Copies only installed authored entries into a current-version configuration.
    /// Ordinary registrations, tags and effective-table state are not exported.
    pub fn configuration(&self) -> BindingConfiguration {
        BindingConfiguration::new(self.authored_entries().collect())
    }

    fn authored_entries(&self) -> impl Iterator<Item = ConfiguredBinding> + '_ {
        self.layers.iter().flatten().filter(|entry| entry.authored).map(|entry| entry.assignment)
    }

    /// Serializes the authored configuration returned by [`Self::configuration`].
    /// Serialization errors propagate without changing the table.
    pub fn configuration_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&self.configuration())
    }

    /// Decodes configuration JSON, then uses [`Self::replace_configuration`] for admission.
    /// Parse or validation failure preserves installed entries; the supplied predicate owns
    /// whether each named action is declared for this table.
    pub fn load_configuration_json(&mut self, source: &str, is_declared: impl FnMut(ActionId) -> bool) -> Result<(), BindingConfigurationError> {
        let configuration = serde_json::from_str(source).map_err(BindingConfigurationError::InvalidJson)?;
        self.replace_configuration(configuration, is_declared)
    }

    /// Validates and installs one authored assignment in its named layer.
    /// Existing authored entries for that layer/pattern are replaced while ordinary entries
    /// remain. Repeating the already matching authored assignment follows the existing no-op
    /// check. `Remove` still obeys priority and protected-pattern admission.
    pub fn set_override(&mut self, assignment: ConfiguredBinding, mut is_declared: impl FnMut(ActionId) -> bool) -> Result<(), BindingConfigurationError> {
        self.validate_configured(assignment, 0, &mut is_declared)?;
        let layer = &mut self.layers[assignment.layer as usize];
        let matching = |entry: &BindingEntry| entry.assignment.pattern == assignment.pattern;

        if layer
            .iter()
            .rfind(|entry| matching(entry))
            .is_some_and(|entry| entry.authored && entry.assignment == assignment)
            && layer.iter().filter(|entry| entry.authored && matching(entry)).count() == 1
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

    /// Removes authored entries for the exact pattern in the supplied layer.
    /// Returns `true` when an authored entry was removed and the cache invalidated. Remaining
    /// ordinary or other-layer assignments may still match the pattern.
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

        if self
            .layers
            .iter()
            .flatten()
            .any(|entry| entry.assignment.pattern == pattern && entry.assignment.priority == BindingPriority::Hard)
        {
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
        self.resolved.get_or_init(|| ResolvedBindings::build(&self.layers))
    }

    /// Lazily materializes the coherent effective lookup and display projections if needed.
    /// This operates on the owned cache; it neither polls input nor dispatches commands.
    pub fn resolve(&self) {
        self.table();
    }

    /// Resolves the current table and returns its wrapping mutation revision.
    /// The `u64` may wrap; it is a change hint, not a globally unique identity or an
    /// activation credential.
    pub fn effective_revision(&self) -> u64 {
        self.resolve();
        self.revision
    }

    /// Returns the effective action ID for this exact input pattern.
    /// An unsupported key or winning removal marker yields `None`. The cache materializes
    /// on demand; a match does not establish definition validity or current executability.
    pub fn lookup(&self, pattern: &InputPattern) -> Option<ActionId> {
        self.lookup_binding(pattern).map(|binding| binding.action_id)
    }

    /// Returns copied effective assignment metadata for this exact pattern.
    /// Unsupported patterns and winning removal markers have no effective assignment.
    pub fn lookup_binding(&self, pattern: &InputPattern) -> Option<EffectiveBinding> {
        self.table().inputs.get(pattern)?.effective()
    }

    /// Resolves logical and known physical candidates under the existing precedence tuple.
    /// The supplied modifiers are exact requirements. Physical identity alone grants no
    /// priority; the result is a binding match, not command execution admission.
    pub fn lookup_key(&self, logical: KeyCode, physical: PhysicalKeyCode, modifiers: Modifiers) -> Option<ActionId> {
        self.lookup_key_binding(logical, physical, modifiers).map(|binding| binding.action_id)
    }

    /// Combines effective logical and physical candidates and returns the precedence winner.
    /// Candidates compare priority, layer and stored registration ordinal. Unknown physical
    /// keys contribute no candidate; effective-table lookup does not qualify an input event.
    pub fn lookup_key_binding(&self, logical: KeyCode, physical: PhysicalKeyCode, modifiers: Modifiers) -> Option<EffectiveBinding> {
        let logical = self.lookup_binding(&InputPattern::from_key_modifiers(logical, modifiers));
        let physical = InputPattern::from_physical_key_modifiers(physical, modifiers)
            .ok()
            .and_then(|pattern| self.lookup_binding(&pattern));

        logical.into_iter().chain(physical).max_by_key(|binding| binding.precedence())
    }

    /// Borrows effective assignments for an action in display order.
    /// Higher priority precedes later layer, then earlier registration within that class.
    /// No assignments returns an empty slice; shadowed entries and removal markers are excluded.
    pub fn effective_bindings(&self, action: ActionId) -> &[EffectiveBinding] {
        self.table().actions.get(&action).map_or(&[], Vec::as_slice)
    }

    /// Copies the first effective assignment in display order, or returns `None`.
    pub fn preferred_binding(&self, action: ActionId) -> Option<EffectiveBinding> {
        self.effective_bindings(action).first().copied()
    }

    /// Returns the first effective display-order assignment accepted by the supplied predicate.
    /// This presentation filter does not change matching, registration or action availability.
    pub fn preferred_binding_where(&self, action: ActionId, admits: impl FnMut(&EffectiveBinding) -> bool) -> Option<EffectiveBinding> {
        self.effective_bindings(action).iter().copied().find(admits)
    }

    /// Tests whether any effective physical assignment uses this exact modifier mask.
    /// This does not test one particular key's collision, admit a recorded response or
    /// promise OS delivery; the input owner decides how to use the result.
    pub fn has_effective_physical_binding(&self, modifiers: Modifiers) -> bool {
        self.table().physical_modifier_mask & (1 << modifier_index(modifiers)) != 0
    }

    /// Iterates stored exact-pattern entries shadowed by the current winner.
    /// Ordinary and authored entries, including removal markers, participate. This diagnostic
    /// uses the lazy resolved table without changing registration or matching precedence.
    pub fn conflicts(&self) -> impl Iterator<Item = BindingConflict> + '_ {
        let table = self.table();

        self.layers
            .iter()
            .flat_map(|layer| layer.iter().enumerate())
            .filter_map(move |(ordinal, entry)| {
                let winner = table.inputs.get(&entry.assignment.pattern)?;
                (winner.ordinal != ordinal || winner.assignment.layer != entry.assignment.layer).then_some(BindingConflict {
                    winner:   winner.assignment,
                    shadowed: entry.assignment,
                })
            })
    }

    /// Tests whether the exact pattern has an effective Action target.
    /// A stored entry or winning removal marker alone does not make this return `true`.
    pub fn has_binding(&self, pattern: &InputPattern) -> bool {
        self.lookup(pattern).is_some()
    }
}

impl Default for BindingRegistry {
    /// Constructs the same empty registry as [`Self::new`] without built-in registrations.
    fn default() -> Self {
        Self::new()
    }
}
