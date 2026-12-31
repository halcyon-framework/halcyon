//! Column identities, raw configuration and versioned stored order.
//!
//! [`ColumnModel`] keeps visible and hidden columns in one source order.
//! [`crate::engines::column_geometry::ColumnGeometryEngine`] resolves supported
//! configuration during the owning layout cycle. Callers preserve logical
//! identity, coherent width bounds and ordinary mutation/invalidation ownership;
//! constructors and builders do not perform geometry validation.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

/// Horizontal domain selected for a column's resolved geometry.
///
/// The geometry owner partitions visible columns by this value. Consumers apply
/// the corresponding scrolling and pinned placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColumnScrollDomain {
    /// Participates in horizontal scrolling; the default domain.
    Scrollable,

    /// Occupies the left pinned partition, independent of horizontal scroll offset.
    PinnedLeft,

    /// Occupies the right pinned partition, independent of horizontal scroll offset.
    PinnedRight,
}

impl Default for ColumnScrollDomain {
    /// Selects [`Scrollable`](Self::Scrollable).
    fn default() -> Self {
        Self::Scrollable
    }
}

/// Opaque column identity shared by configuration and geometry projections.
///
/// Generated and reconstructed values use the same `u64` namespace. Callers keep
/// identities stable for a logical column and prevent collisions between generated,
/// persisted and provider-supplied values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ColumnId(u64);

impl ColumnId {
    /// Takes the next value from the local atomic sequence, starting at one.
    ///
    /// The relaxed atomic counter wraps on overflow. Raw reconstructed values do not
    /// reserve values in this sequence; this method does not validate their uniqueness.
    pub fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        ColumnId(COUNTER.fetch_add(1, Ordering::Relaxed))
    }

    /// Reconstructs an identity from the supplied raw value.
    ///
    /// Does not reserve the value or advance the generator. The caller preserves
    /// identity and uniqueness within the consuming model.
    pub const fn from_raw(raw: u64) -> Self {
        ColumnId(raw)
    }

    /// Copies the underlying value for persistence, interchange or diagnostics.
    pub const fn raw(&self) -> u64 {
        self.0
    }
}

impl Default for ColumnId {
    /// Generates an identity through [`new`](Self::new).
    fn default() -> Self {
        Self::new()
    }
}

/// Lower-width floor used by user-resize commits and elastic-width freezing.
///
/// Raw constructors, fields and ordinary width setters do not apply this floor.
/// Those operations still depend on caller-supplied coherent bounds.
pub const MIN_COL_WIDTH: f32 = 32.0;

/// Raw configuration for one logically identified column.
///
/// All fields are public and mutable. Keep `id` stable for the logical column,
/// supply coherent bounds and use the owning model/layout path for changes.
/// Builders only store values; geometry resolution enforces its own supported
/// domain and elastic-column constraints.
#[derive(Debug, Clone)]
pub struct Column {
    /// Logical identity; callers preserve stability and uniqueness in the model.
    pub id: ColumnId,

    /// Raw lower bound used by geometry resolution; defaults to `0.0`.
    pub min_width: f32,

    /// Raw upper bound used by geometry resolution; defaults to positive infinity.
    pub max_width: f32,

    /// Raw preferred width used for fixed columns and nonpositive-flex fallback.
    pub preferred_width: f32,

    /// Optional elastic weight. Geometry requires visible elastic columns to be scrollable and permits at most one.
    pub flex: Option<f32>,

    /// Optional measured width floor used when elastic resolution has positive total flex.
    ///
    /// The resolver takes the greater of the flex share and this floor, then applies
    /// the column bounds. Fixed columns and nonpositive-flex fallback use preferred
    /// width instead. The consuming widget supplies measured content width.
    pub content_width: Option<f32>,

    /// Whether geometry includes the column; hidden columns retain their model positions.
    pub visible: bool,

    /// Scrollable, left-pinned or right-pinned placement; defaults to `Scrollable`.
    pub scroll_domain: ColumnScrollDomain,

    /// User-resize permission, checked by `commit_user_resize`; defaults to `true`.
    pub resizable: bool,

    /// Reorder permission. Accepted reorder permutations preserve locked full-model indices, including hidden columns.
    pub reorderable: bool,

    /// Whether the view exposes sorting; the provider still decides whether it accepts a sort request.
    pub sortable: bool,
}

impl Column {
    /// Creates a fresh identity with the supplied raw preferred width.
    ///
    /// Bounds start at zero and positive infinity; flex and content width are absent.
    /// The column is visible, scrollable, resizable, reorderable and sortable. No
    /// width or configuration validation runs here.
    pub fn new(preferred_width: f32) -> Self {
        Self {
            id: ColumnId::new(),
            min_width: 0.0,
            max_width: f32::INFINITY,
            preferred_width,
            flex: None,
            content_width: None,
            visible: true,
            scroll_domain: ColumnScrollDomain::default(),
            resizable: true,
            reorderable: true,
            sortable: true,
        }
    }

    /// Creates the same raw defaults as [`new`](Self::new) with the supplied identity.
    ///
    /// The caller preserves identity uniqueness. The constructor does not reserve
    /// the identity in the generator or validate the preferred width.
    pub fn with_id(id: ColumnId, preferred_width: f32) -> Self {
        Self {
            id,
            min_width: 0.0,
            max_width: f32::INFINITY,
            preferred_width,
            flex: None,
            content_width: None,
            visible: true,
            scroll_domain: ColumnScrollDomain::default(),
            resizable: true,
            reorderable: true,
            sortable: true,
        }
    }

    /// Stores the raw lower width bound and returns the column.
    pub fn with_min_width(mut self, min_width: f32) -> Self {
        self.min_width = min_width;
        self
    }

    /// Stores the raw upper width bound and returns the column.
    pub fn with_max_width(mut self, max_width: f32) -> Self {
        self.max_width = max_width;
        self
    }

    /// Stores `Some(content_width)` as the measured elastic floor; see [`content_width`](Self::content_width).
    pub fn with_content_width(mut self, content_width: f32) -> Self {
        self.content_width = Some(content_width);
        self
    }

    /// Stores `Some(flex)` without validating its value or scroll-domain compatibility.
    pub fn with_flex(mut self, flex: f32) -> Self {
        self.flex = Some(flex);
        self
    }

    /// Stores whether geometry should include this column.
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Stores the domain without reconciling an existing elastic weight.
    pub fn with_scroll_domain(mut self, domain: ColumnScrollDomain) -> Self {
        self.scroll_domain = domain;
        self
    }

    /// Stores the user-resize permission flag.
    pub fn with_resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Stores whether accepted reorder permutations may move this column.
    pub fn with_reorderable(mut self, reorderable: bool) -> Self {
        self.reorderable = reorderable;
        self
    }

    /// Stores whether the view exposes a user sort request for this column.
    pub fn with_sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }
}

/// Stored column order and a mutation version for the owning tabular component.
///
/// The vector includes hidden columns. Lookups use the first matching ID;
/// construction does not check uniqueness or width/domain compatibility.
/// Mutations update the counter as documented by each method. Consumers observe
/// that counter and perform lawful geometry and tree invalidation explicitly.
#[derive(Debug)]
pub struct ColumnModel {
    // Source order includes hidden columns; version tracks these mutation paths.
    columns: Vec<Column>,
    version: u64,
}

impl ColumnModel {
    /// Creates an empty model with version zero.
    pub fn new() -> Self {
        Self {
            columns: Vec::new(),
            version: 0,
        }
    }

    /// Stores the supplied vector unchanged with version zero.
    ///
    /// The caller supplies unique logical IDs and coherent geometry configuration.
    pub fn with_columns(columns: Vec<Column>) -> Self {
        Self { columns, version: 0 }
    }

    /// Copies the mutation counter.
    ///
    /// The counter follows each mutator's actual rules; it is not an observer or a
    /// proof that every increment represents a distinct semantic value.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Borrows all columns in stored source order, including hidden columns.
    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    /// Iterates visible columns in their existing relative source order.
    pub fn visible_columns(&self) -> impl Iterator<Item = &Column> {
        self.columns.iter().filter(|c| c.visible)
    }

    /// Returns the number of stored columns, including hidden ones.
    pub fn len(&self) -> usize {
        self.columns.len()
    }

    /// Returns whether no columns are stored.
    pub fn is_empty(&self) -> bool {
        self.columns.is_empty()
    }

    /// Borrows the first column with the supplied identity through a linear search.
    pub fn get(&self, id: ColumnId) -> Option<&Column> {
        self.columns.iter().find(|c| c.id == id)
    }

    /// Returns the first matching column's full source index through a linear search.
    pub fn index_of(&self, id: ColumnId) -> Option<usize> {
        self.columns.iter().position(|c| c.id == id)
    }

    /// Appends the supplied column and increments the version once.
    ///
    /// Identity/configuration validation and tree invalidation remain with the caller.
    pub fn push(&mut self, column: Column) {
        self.columns.push(column);
        self.version += 1;
    }

    /// Inserts the supplied column at the full source index and increments the version.
    ///
    /// # Panics
    ///
    /// Panics when `index` exceeds the current length. Identity and configuration
    /// are stored without validation.
    pub fn insert(&mut self, index: usize, column: Column) {
        self.columns.insert(index, column);
        self.version += 1;
    }

    /// Removes and returns the first matching column, incrementing the version once.
    ///
    /// Returns `None` without changing the model when the ID is absent.
    pub fn remove(&mut self, id: ColumnId) -> Option<Column> {
        if let Some(index) = self.index_of(id) {
            self.version += 1;
            Some(self.columns.remove(index))
        } else {
            None
        }
    }

    /// Updates the first matching column's visibility and increments the version on change.
    ///
    /// Returns `false` for a missing ID or equal flag. The caller schedules ordinary
    /// geometry/layout invalidation.
    pub fn set_visible(&mut self, id: ColumnId, visible: bool) -> bool {
        if let Some(col) = self.columns.iter_mut().find(|c| c.id == id) {
            if col.visible != visible {
                col.visible = visible;
                self.version += 1;
                return true;
            }
        }

        false
    }

    /// Stores the raw preferred width on the first matching column.
    ///
    /// Returns `true` and increments the version whenever the ID exists, including
    /// an equal width. This path does not check the user-resize permission or clamp.
    pub fn set_preferred_width(&mut self, id: ColumnId, width: f32) -> bool {
        if let Some(col) = self.columns.iter_mut().find(|c| c.id == id) {
            col.preferred_width = width;
            self.version += 1;
            return true;
        }

        false
    }

    /// Updates the first matching column's optional measured elastic floor.
    ///
    /// `None` clears the floor. Increments the version and returns `true` only when
    /// the stored option compares unequal; missing/equal values return `false`.
    pub fn set_content_width(&mut self, id: ColumnId, width: Option<f32>) -> bool {
        if let Some(col) = self.columns.iter_mut().find(|c| c.id == id) {
            if col.content_width != width {
                col.content_width = width;
                self.version += 1;
                return true;
            }
        }

        false
    }

    /// Commits a user-resize width for the first matching resizable column.
    ///
    /// Missing or nonresizable targets return `false`. Applies the lower floor
    /// `min_width.max(MIN_COL_WIDTH)` with `max`, then applies `max_width` with
    /// `min`; the caller supplies coherent bounds. Clears any elastic weight and
    /// stores the resulting preferred width. Returns `true` and increments the
    /// version once if either stored value changes. Pointer handling, neighboring
    /// widths and layout remain with their existing owners.
    pub fn commit_user_resize(&mut self, id: ColumnId, proposed_width: f32) -> bool {
        // User resizing requires both a current column and its resize permission.
        // Refuse either condition before calculating or changing width state.
        let Some(col) = self.columns.iter_mut().find(|c| c.id == id) else {
            return false;
        };

        if !col.resizable {
            return false;
        }

        let floor = col.min_width.max(MIN_COL_WIDTH);
        let new_width = proposed_width.max(floor).min(col.max_width);

        // Apply fixed sizing and preferred width as one model change.
        // Equal width can still retire an existing elastic weight.
        let mut changed = false;

        if col.flex.is_some() {
            col.flex = None;
            changed = true;
        }

        if col.preferred_width != new_width {
            col.preferred_width = new_width;
            changed = true;
        }

        // Advance the version once for the combined mutation.
        if changed {
            self.version += 1;
        }

        changed
    }

    /// Freezes the supplied elastic columns at caller-provided resolved widths.
    ///
    /// Missing IDs and already-fixed columns are skipped. Each applicable width uses
    /// the same lower-floor/max-width operations as user resizing, then clears flex.
    /// The supplied pairs are not filtered by visibility or user-resize permission.
    /// Returns `true` and increments the version once overall when any elastic
    /// column is frozen; the method does not discover frame geometry itself.
    pub fn freeze_elastic_widths<I>(&mut self, widths: I) -> bool
    where
        I: IntoIterator<Item = (ColumnId, f32)>,
    {
        let mut changed = false;

        for (id, resolved_width) in widths {
            // Freeze only supplied IDs that still exist and remain elastic.
            // Fixed or removed columns contribute no mutation.
            let Some(col) = self.columns.iter_mut().find(|c| c.id == id) else {
                continue;
            };

            if col.flex.is_none() {
                continue;
            }

            let floor = col.min_width.max(MIN_COL_WIDTH);
            let frozen_width = resolved_width.max(floor).min(col.max_width);

            col.flex = None;
            changed = true;

            if col.preferred_width != frozen_width {
                col.preferred_width = frozen_width;
            }
        }

        if changed {
            self.version += 1;
        }

        changed
    }

    /// Changes the first matching column's domain and increments the version once.
    ///
    /// Returns `false` for a missing ID or equal domain. A change to either pinned
    /// domain clears flex; an equal-domain call leaves the existing flex untouched.
    pub fn set_scroll_domain(&mut self, id: ColumnId, domain: ColumnScrollDomain) -> bool {
        if let Some(col) = self.columns.iter_mut().find(|c| c.id == id) {
            if col.scroll_domain != domain {
                col.scroll_domain = domain;

                // INV-SCROLL-DOMAIN-ELASTIC: Pinned columns must not be elastic.
                // Clear flex when pinning to prevent geometry engine panic.
                if domain != ColumnScrollDomain::Scrollable {
                    col.flex = None;
                }

                self.version += 1;
                return true;
            }
        }

        false
    }

    /// Changes the first matching column's raw optional elastic weight.
    ///
    /// Returns `true` and increments the version on unequal values. Missing/equal
    /// values return `false`; domain compatibility is checked by geometry resolution.
    pub fn set_flex(&mut self, id: ColumnId, flex: Option<f32>) -> bool {
        if let Some(col) = self.columns.iter_mut().find(|c| c.id == id) {
            if col.flex != flex {
                col.flex = flex;
                self.version += 1;
                return true;
            }
        }

        false
    }

    // A complete reorder preserves each locked column's full source index.
    // SPEC-HAL-182 INV-COL-REORDER-LOCK-1 checks locked positions in the complete order, including hidden columns.
    pub(crate) fn preserves_reorder_locks(&self, new_order: &[ColumnId]) -> bool {
        self.columns
            .iter()
            .enumerate()
            .all(|(index, column)| column.reorderable || new_order.get(index) == Some(&column.id))
    }

    // An adjacent exchange requires both source neighbors to be reorderable.
    pub(crate) fn adjacent_reorder_indices(&self, id: ColumnId, step: isize) -> Option<(usize, usize)> {
        let from = self.index_of(id)?;
        let to = from.checked_add_signed(step)?;
        let neighbor = self.columns.get(to)?;

        (self.columns[from].reorderable && neighbor.reorderable).then_some((from, to))
    }

    // Reconstruct a visible-domain drag in full source order without moving locked slots.
    pub(crate) fn locked_drag_candidate(&self, dragged_id: ColumnId, admitted: &[ColumnId], proposed_index: usize) -> Option<(Vec<ColumnId>, usize)> {
        let dragged = self.get(dragged_id)?;

        // A locked dragged column cannot produce a reorder candidate.
        if !dragged.reorderable {
            return None;
        }

        let slots: Vec<_> = self
            .columns
            .iter()
            .enumerate()
            .filter(|(_, column)| column.visible && column.scroll_domain == dragged.scroll_domain)
            .collect();

        // Qualify the exact current visible sequence for this scroll domain.
        if !slots.iter().map(|(_, column)| column.id).eq(admitted.iter().copied()) {
            return None;
        }

        let original = admitted.iter().position(|id| *id == dragged_id)?;

        // Only visible members of this domain exchange slots. Hidden columns
        // and other domains retain their positions. Since this is one insertion,
        // visible locked columns bound a contiguous interval containing original.
        let first = slots[..original]
            .iter()
            .rposition(|(_, column)| !column.reorderable)
            .map_or(0, |index| index + 1);
        let last = slots[original + 1..]
            .iter()
            .position(|(_, column)| !column.reorderable)
            .map_or(slots.len() - 1, |offset| original + offset);
        let insertion = proposed_index.clamp(first, last);

        let mut visible_order = admitted.to_vec();
        visible_order.remove(original);
        visible_order.insert(insertion, dragged_id);

        // Map the visible permutation back into complete source order.
        let mut order: Vec<_> = self.columns.iter().map(|column| column.id).collect();
        for ((index, _), id) in slots.into_iter().zip(visible_order) {
            order[index] = id;
        }

        Some((order, insertion))
    }

    /// Applies a complete identity permutation that preserves locked source indices.
    ///
    /// Returns `false` for locked displacement or an unchanged order. An accepted
    /// permutation clones the existing columns into that order and increments the
    /// version once; hidden columns participate in the complete order.
    ///
    /// # Panics
    ///
    /// With debug assertions enabled, malformed length, duplicate IDs or unknown IDs
    /// panic. Those branches return `false` in release builds. This operation does
    /// not add, remove or otherwise reconfigure columns.
    pub fn reorder(&mut self, new_order: &[ColumnId]) -> bool {
        // The candidate needs one position for every stored column.
        if new_order.len() != self.columns.len() {
            debug_assert!(false, "reorder: new_order length mismatch");
            return false;
        }

        // Validate unique model membership before consulting reorder locks.
        let mut seen = std::collections::HashSet::with_capacity(new_order.len());
        for id in new_order {
            // Each candidate ID occurs at most once.
            if !seen.insert(id) {
                debug_assert!(false, "reorder: duplicate ColumnId {:?}", id);
                return false;
            }

            // Every candidate ID must still belong to this model.
            if self.index_of(*id).is_none() {
                debug_assert!(false, "reorder: unknown ColumnId {:?}", id);
                return false;
            }
        }

        // Locked columns retain full-model indices, including hidden positions.
        if !self.preserves_reorder_locks(new_order) {
            return false;
        }

        // An identical permutation produces no mutation or version increment.
        let already_ordered = self.columns.iter().zip(new_order.iter()).all(|(c, id)| c.id == *id);

        if already_ordered {
            return false;
        }

        // Clone into candidate order only after every refusal check has passed.
        let mut reordered = Vec::with_capacity(self.columns.len());
        for id in new_order {
            let idx = self.columns.iter().position(|c| c.id == *id).unwrap();
            reordered.push(self.columns[idx].clone());
        }

        self.columns = reordered;
        self.version += 1;

        true
    }

    /// Removes all columns and increments the version, even when already empty.
    pub fn clear(&mut self) {
        self.columns.clear();
        self.version += 1;
    }
}

impl Default for ColumnModel {
    /// Creates an empty model with version zero.
    fn default() -> Self {
        Self::new()
    }
}
