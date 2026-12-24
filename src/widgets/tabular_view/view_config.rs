//! Explicit column-configuration and requested-sort persistence helpers.
//!
//! [`ViewConfigKey`] selects a caller-owned view identity and [`ViewConfigStore`]
//! supplies the backend. Free functions use the exact `halcyon.view.config`
//! envelope tag, normalize known keys and conditionally reconcile structure.
//! They do not automatically dispatch [`ViewConfigSchema`] implementations.
//!
//! Existing HAL-185 configuration scope and HAL-353 requested-sort ownership
//! remain separate from resolved geometry, provider-applied order and input state.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{column::ColumnModel, column_config::ColumnConfigurationState, data_adapter::SortSpec};

// Raw storage identity and its enablement test.

/// Raw three-string persistence identity.
///
/// Storage uses unescaped colon concatenation. Only a nonempty `view_id` enables
/// the helpers' persistence path; no namespace/type validation is implied.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ViewConfigKey {
    /// Application namespace string supplied to storage-key construction.
    pub app_namespace: String,
    /// Widget discriminator used by envelope matching.
    pub widget_type:   String,
    /// View-instance string; only emptiness controls persistence enablement.
    pub view_id:       String,
}

impl ViewConfigKey {
    /// Joins the three raw strings as `app_namespace:widget_type:view_id`, without escaping or validation.
    pub fn storage_key(&self) -> String {
        format!("{}:{}:{}", self.app_namespace, self.widget_type, self.view_id)
    }

    /// Returns `true` exactly when `view_id` is nonempty.
    pub fn is_persistence_enabled(&self) -> bool {
        !self.view_id.is_empty()
    }
}

// Stored envelope fields; free functions admit their metadata explicitly.

/// Raw serialized envelope around configuration JSON.
///
/// The existing free functions use schema tag `halcyon.view.config` and apply their
/// own metadata checks. Constructing or deserializing this struct does not itself
/// admit a view identity, structure match or normalized payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewConfigEnvelope {
    /// Raw schema tag; current free functions compare `halcyon.view.config`.
    pub schema:         String,
    /// Stored widget discriminator.
    pub widget_type:    String,
    /// Stored view-instance identity; not every decoder compares it.
    pub view_id:        String,
    /// Stored model fingerprint used by column decoders to choose reconciliation.
    pub structure_hash: String,
    /// Owned raw payload; existing values can remain malformed or `Null` after normalization.
    pub data:           serde_json::Value,
}

// Optional extension contract, not automatically dispatched by the free functions.

/// Widget-specific schema extension point.
///
/// The existing free functions do not invoke this trait automatically; consumers
/// must choose any implementation-specific hashing or normalization explicitly.
pub trait ViewConfigSchema {
    /// Widget discriminator supplied by this schema implementation.
    const WIDGET_TYPE: &'static str;
    /// Returns this implementation's structure fingerprint for its current model.
    fn structure_hash(&self) -> String;
    /// Transforms raw data using the supplied live model under the implementation's own normalization rules.
    fn normalize(raw: serde_json::Value, live_model: &Self) -> serde_json::Value;
}

// The backend owns persistence and error/durability behavior.

/// Backend contract for loading, saving and clearing raw configuration values.
///
/// The backend defines persistence, failure and durability semantics. Unit-returning
/// writes provide no framework-level atomicity or durable-write receipt.
pub trait ViewConfigStore {
    /// Returns the backend's raw stored value, or `None`; the signature does not distinguish absence from backend failure.
    fn load(&self, key: &ViewConfigKey) -> Option<serde_json::Value>;
    /// Saves a raw value under the backend's own persistence/error contract.
    fn save(&self, key: &ViewConfigKey, value: &serde_json::Value);
    /// Clears the key under the backend's own persistence/error contract.
    fn clear(&self, key: &ViewConfigKey);
}

// Existing ordered configuration fingerprint.

/// Computes the existing `sha256:`-prefixed lowercase fingerprint of the ordered model.
///
/// Each column contributes raw-ID little-endian bytes, its scroll-domain Debug
/// text and preferred-width little-endian bytes, in model order. Other configuration
/// fields are not inputs; this function does not normalize or mutate the model.
pub fn compute_structure_hash(model: &ColumnModel) -> String {
    let mut hasher = Sha256::new();
    for col in model.columns() {
        hasher.update(col.id.raw().to_le_bytes());
        hasher.update(format!("{:?}", col.scroll_domain).as_bytes());
        hasher.update(col.preferred_width.to_le_bytes());
    }

    let result = hasher.finalize();
    format!("sha256:{:x}", result)
}

// Structural reconciliation against the supplied live model.

/// Reconciles raw column data against live identities.
///
/// Filters unknown saved IDs while retaining duplicates and saved order, then
/// appends live IDs absent from that order. Pin/hidden collections are filtered
/// independently. Width entries require a known numeric ID and finite positive
/// numeric value. Raw `sort` data passes through.
///
/// If no reconciled entry is visible, the hidden list is cleared; an empty live
/// model still remains empty. This is not a uniqueness or full-schema validator.
pub fn reconcile_json(raw_data: &serde_json::Value, live_model: &ColumnModel) -> serde_json::Value {
    let live_ids: std::collections::HashSet<u64> = live_model.columns().iter().map(|c| c.id.raw()).collect();

    // Extract column_order or default to empty.
    let saved_order: Vec<u64> = raw_data
        .get("column_order")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    // Keep known IDs in saved order.
    let mut reconciled_order: Vec<u64> = saved_order.into_iter().filter(|id| live_ids.contains(id)).collect();

    // Append new live columns not in saved order.
    let saved_set: std::collections::HashSet<u64> = reconciled_order.iter().copied().collect();
    for col in live_model.columns() {
        if !saved_set.contains(&col.id.raw()) {
            reconciled_order.push(col.id.raw());
        }
    }

    // Filter hidden/pinned sets to valid IDs.
    let filter_set = |key: &str| -> Vec<u64> {
        raw_data
            .get(key)
            .and_then(|v| serde_json::from_value::<Vec<u64>>(v.clone()).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|id| live_ids.contains(id))
            .collect()
    };

    let hidden: Vec<u64> = filter_set("hidden");
    let pinned_left: Vec<u64> = filter_set("pinned_left");
    let pinned_right: Vec<u64> = filter_set("pinned_right");
    let mut preferred_widths = serde_json::Map::new();

    // Parse numeric IDs and widths before checking live membership and finite positive values.
    if let Some(saved_widths) = raw_data.get("preferred_widths").and_then(|value| value.as_object()) {
        for (raw_id, value) in saved_widths {
            let Some(id) = raw_id.parse::<u64>().ok() else {
                continue;
            };

            let Some(width) = value.as_f64() else {
                continue;
            };

            if live_ids.contains(&id) && width.is_finite() && width > 0.0 {
                preferred_widths.insert(raw_id.clone(), value.clone());
            }
        }
    }

    let sort = raw_data.get("sort").cloned().unwrap_or(serde_json::Value::Null);

    // Clear hidden when no reconciled entry is visible; an empty model stays empty.
    let hidden_set: std::collections::HashSet<u64> = hidden.iter().copied().collect();
    let visible_count = reconciled_order.iter().filter(|id| !hidden_set.contains(id)).count();
    let final_hidden = if visible_count == 0 {
        // Drop all hidden to make everything visible.
        Vec::new()
    } else {
        hidden
    };

    serde_json::json!({
        "column_order": reconciled_order,
        "preferred_widths": preferred_widths,
        "hidden": final_hidden,
        "pinned_left": pinned_left,
        "pinned_right": pinned_right,
        "sort": sort,
    })
}

// Known-key/default projection without validation of existing shapes.

/// Projects known configuration keys and supplies defaults only for absent keys.
///
/// Keeps existing values, including malformed shapes or `Null`, drops unknown
/// keys and supplies empty collections plus a null sort where absent. Does not
/// validate, reconcile against a model or call `ViewConfigSchema`.
pub fn normalize_json(raw: &serde_json::Value) -> serde_json::Value {
    let column_order = raw.get("column_order").cloned().unwrap_or(serde_json::json!([]));
    let preferred_widths = raw.get("preferred_widths").cloned().unwrap_or(serde_json::json!({}));
    let hidden = raw.get("hidden").cloned().unwrap_or(serde_json::json!([]));
    let pinned_left = raw.get("pinned_left").cloned().unwrap_or(serde_json::json!([]));
    let pinned_right = raw.get("pinned_right").cloned().unwrap_or(serde_json::json!([]));
    let sort = raw.get("sort").cloned().unwrap_or(serde_json::Value::Null);

    serde_json::json!({
        "column_order": column_order,
        "preferred_widths": preferred_widths,
        "hidden": hidden,
        "pinned_left": pinned_left,
        "pinned_right": pinned_right,
        "sort": sort,
    })
}

// Explicit save/load/apply/reset operations.

/// Saves current model columns when the key is enabled.
///
/// If a prior envelope decodes, preserves its raw `sort` field without complete
/// schema/widget/view/hash admission. Normalizes the resulting payload, creates
/// current envelope metadata and delegates storage. It does not preserve old
/// saved column bytes or certify backend durability.
pub fn save_column_config(model: &ColumnModel, key: &ViewConfigKey, store: &dyn ViewConfigStore) {
    if !key.is_persistence_enabled() {
        return;
    }

    let state = ColumnConfigurationState::from_model(model);
    let mut data_json = serde_json::to_value(&state).unwrap_or(serde_json::json!({}));

    if let Some(existing) = store.load(key)
        && let Ok(existing) = serde_json::from_value::<ViewConfigEnvelope>(existing)
        && let Some(sort) = existing.data.get("sort")
    {
        data_json["sort"] = sort.clone();
    }

    let canonical = normalize_json(&data_json);

    let envelope = ViewConfigEnvelope {
        schema:         "halcyon.view.config".to_string(),
        widget_type:    key.widget_type.clone(),
        view_id:        key.view_id.clone(),
        structure_hash: compute_structure_hash(model),
        data:           canonical,
    };

    let envelope_json = serde_json::to_value(&envelope).unwrap_or(serde_json::json!({}));
    store.save(key, &envelope_json);
}

/// Saves current model columns with the supplied requested sort when enabled.
///
/// The specification is a preference for provider revalidation, not applied-order
/// truth. Serialization retains the existing fallback/conditional-save behavior;
/// no provider query or sort execution occurs here.
pub fn save_sort_preference(model: &ColumnModel, spec: &SortSpec, key: &ViewConfigKey, store: &dyn ViewConfigStore) {
    if !key.is_persistence_enabled() {
        return;
    }

    let state = ColumnConfigurationState::from_model(model);
    let mut data = serde_json::to_value(&state).unwrap_or(serde_json::json!({}));
    data["sort"] = serde_json::to_value(spec).unwrap_or(serde_json::Value::Null);

    let envelope = ViewConfigEnvelope {
        schema:         "halcyon.view.config".to_string(),
        widget_type:    key.widget_type.clone(),
        view_id:        key.view_id.clone(),
        structure_hash: compute_structure_hash(model),
        data:           normalize_json(&data),
    };

    if let Ok(value) = serde_json::to_value(envelope) {
        store.save(key, &value);
    }
}

/// Decodes a requested sort after matching schema, widget type and view ID.
///
/// Returns `None` on decode/matching failure. Does not test key enablement,
/// structure hash, provider support or the currently applied order.
pub fn sort_preference_from_raw_json(key: &ViewConfigKey, raw: &serde_json::Value) -> Option<SortSpec> {
    let envelope = serde_json::from_value::<ViewConfigEnvelope>(raw.clone()).ok()?;

    if envelope.schema != "halcyon.view.config" || envelope.widget_type != key.widget_type || envelope.view_id != key.view_id {
        return None;
    }

    serde_json::from_value(envelope.data.get("sort")?.clone()).ok()
}

/// Saves current model columns with a null sort when enabled.
///
/// Does not load prior saved columns or call `ViewConfigStore::clear`; existing
/// saved column bytes are replaced by the current model snapshot.
pub fn clear_sort_preference(model: &ColumnModel, key: &ViewConfigKey, store: &dyn ViewConfigStore) {
    if !key.is_persistence_enabled() {
        return;
    }

    let state = ColumnConfigurationState::from_model(model);
    let mut data = serde_json::to_value(&state).unwrap_or(serde_json::json!({}));
    data["sort"] = serde_json::Value::Null;

    let envelope = ViewConfigEnvelope {
        schema:         "halcyon.view.config".to_string(),
        widget_type:    key.widget_type.clone(),
        view_id:        key.view_id.clone(),
        structure_hash: compute_structure_hash(model),
        data:           normalize_json(&data),
    };

    if let Ok(value) = serde_json::to_value(envelope) {
        store.save(key, &value);
    }
}

/// Loads and applies column preferences, returning the model's actual changed flag.
///
/// An enabled key and stored decodable envelope are required. Admission checks
/// schema and widget type, not the envelope's view ID. Reconciliation occurs only
/// on structure-hash mismatch, followed by normalization and typed decoding.
/// `false` can mean refusal/decode failure or an unchanged model.
pub fn load_and_apply_column_config(substrate: &mut super::TabularSubstrate, key: &ViewConfigKey, store: &dyn ViewConfigStore) -> bool {
    if !key.is_persistence_enabled() {
        return false;
    }

    let Some(raw) = store.load(key) else {
        return false;
    };

    // Deserialize envelope.
    let Ok(envelope) = serde_json::from_value::<ViewConfigEnvelope>(raw) else {
        return false;
    };

    // Validate schema.
    if envelope.schema != "halcyon.view.config" {
        return false;
    }

    // Validate widget_type.
    if envelope.widget_type != key.widget_type {
        return false;
    }

    // Check structure hash — reconcile if mismatch.
    let live_hash = compute_structure_hash(substrate.column_model());
    let data = if envelope.structure_hash != live_hash {
        reconcile_json(&envelope.data, substrate.column_model())
    } else {
        envelope.data
    };

    // Normalize.
    let canonical = normalize_json(&data);

    // Deserialize typed state.
    let Ok(config) = serde_json::from_value::<ColumnConfigurationState>(canonical) else {
        return false;
    };

    // Apply.
    substrate.apply_column_configuration(&config)
}

/// Decodes already-loaded column JSON and returns the substrate's actual changed flag.
///
/// Uses [`column_config_from_raw_json`] without a store read or enablement test.
/// A `false` result is not a distinct decode-versus-unchanged outcome.
pub fn apply_raw_config_json(substrate: &mut super::TabularSubstrate, key: &ViewConfigKey, raw: serde_json::Value) -> bool {
    let Some(config) = column_config_from_raw_json(key, raw, substrate.column_model()) else {
        return false;
    };

    substrate.apply_column_configuration(&config)
}

/// Decodes column preferences against the supplied model.
///
/// Checks schema and widget type but not view ID or key enablement. Reconciles only
/// when structure hashes differ, then normalizes and attempts typed decoding.
/// Returns `None` on an existing decode/admission failure; matching hashes do not
/// trigger an additional live-ID reconciliation.
pub fn column_config_from_raw_json(key: &ViewConfigKey, raw: serde_json::Value, model: &ColumnModel) -> Option<ColumnConfigurationState> {
    let Ok(envelope) = serde_json::from_value::<ViewConfigEnvelope>(raw) else {
        return None;
    };

    // Admit schema and widget type only; this decoder does not test view ID or enablement.
    if envelope.schema != "halcyon.view.config" {
        return None;
    }

    if envelope.widget_type != key.widget_type {
        return None;
    }

    let live_hash = compute_structure_hash(model);
    let data = if envelope.structure_hash != live_hash {
        reconcile_json(&envelope.data, model)
    } else {
        envelope.data
    };

    let canonical = normalize_json(&data);
    let Ok(config) = serde_json::from_value::<ColumnConfigurationState>(canonical) else {
        return None;
    };

    Some(config)
}

/// Applies the caller's reset snapshot if current reorder locks permit it.
///
/// A lock refusal returns before any reset or store clear. Otherwise applies the
/// snapshot while ignoring its changed flag and clears storage only for an enabled
/// key. A disabled key still permits model reset. No return value certifies backend
/// persistence or an actual model change.
pub fn reset_column_config(
    substrate: &mut super::TabularSubstrate,
    default_config: &ColumnConfigurationState,
    key: &ViewConfigKey,
    store: &dyn ViewConfigStore,
) {
    if !substrate.column_model().preserves_reorder_locks(&default_config.column_order) {
        return;
    }

    substrate.apply_column_configuration(default_config);

    if key.is_persistence_enabled() {
        store.clear(key);
    }
}
