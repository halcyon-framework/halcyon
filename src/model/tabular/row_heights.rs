//! Count and height data for tabular and virtualization owners.
//!
//! [`RowHeights`] stores a fixed height or per-row values and a mutation version.
//! It carries no row identity, selection, scrolling or widget ownership. Callers
//! keep count/index usage valid and explicitly coordinate dependent geometry.

/// Raw fixed-height or variable-height row data with a mutation counter.
///
/// Fixed mode stores one height and a row count; variable mode stores one value
/// per row. Values are not normalized. Queries and mutations do not invalidate
/// a tree, rebuild prefix sums or notify observers automatically.
#[derive(Debug, Clone)]
pub struct RowHeights {
    // Fixed mode keeps variable data empty; changing mode preserves the row count.
    fixed_height:     Option<f32>,
    variable_heights: Vec<f32>,
    row_count:        usize,
    height_version:   u64,
}

impl RowHeights {
    /// Creates fixed-height mode with the raw height, zero rows and version zero.
    pub fn with_fixed_height(height: f32) -> Self {
        Self {
            fixed_height:     Some(height),
            variable_heights: Vec::new(),
            row_count:        0,
            height_version:   0,
        }
    }

    /// Creates fixed-height mode with the supplied raw height and row count.
    ///
    /// The version starts at zero; no per-row allocation or height validation occurs.
    pub fn with_fixed_height_count(height: f32, row_count: usize) -> Self {
        Self {
            fixed_height: Some(height),
            variable_heights: Vec::new(),
            row_count,
            height_version: 0,
        }
    }

    /// Creates empty variable-height mode with zero rows and version zero.
    pub fn with_variable_heights() -> Self {
        Self {
            fixed_height:     None,
            variable_heights: Vec::new(),
            row_count:        0,
            height_version:   0,
        }
    }

    /// Returns the stored row count.
    pub fn len(&self) -> usize {
        self.row_count
    }

    /// Returns whether the stored row count is zero.
    pub fn is_empty(&self) -> bool {
        self.row_count == 0
    }

    /// Copies the fixed height, or returns `None` in variable mode.
    pub fn fixed_height(&self) -> Option<f32> {
        self.fixed_height
    }

    /// Returns the fixed height for any index, or the variable value with a zero fallback.
    ///
    /// This query does not enforce that `index` is below the row count. Callers retain
    /// index-validity obligations for their consuming algorithm.
    pub fn height_at(&self, index: usize) -> f32 {
        if let Some(h) = self.fixed_height {
            h
        } else {
            self.variable_heights.get(index).copied().unwrap_or(0.0)
        }
    }

    /// Copies the counter used by consumers to detect height/count mutations.
    ///
    /// Increments follow the individual mutators; no observer or cache refresh runs here.
    pub fn height_version(&self) -> u64 {
        self.height_version
    }

    /// Stores the raw fixed height, clears variable data and increments the version.
    ///
    /// The existing row count is retained. Equal heights still increment the counter.
    pub fn set_fixed_height(&mut self, height: f32) {
        self.fixed_height = Some(height);
        self.variable_heights.clear();
        self.height_version += 1;
    }

    /// Stores a raw height at an existing variable-mode index and increments the version.
    ///
    /// Equal values still increment. Fixed mode and missing variable indices are no-ops.
    pub fn set_height(&mut self, index: usize, height: f32) {
        if self.fixed_height.is_none() {
            if let Some(h) = self.variable_heights.get_mut(index) {
                *h = height;
                self.height_version += 1;
            }
        }
    }

    pub(crate) fn offset_variable_heights(&mut self, offset: f32, mut include: impl FnMut(usize) -> bool) {
        debug_assert!(self.fixed_height.is_none());
        for (index, height) in self.variable_heights.iter_mut().enumerate() {
            if include(index) {
                *height += offset;
            }
        }
        self.height_version += 1;
    }

    /// Replaces a fixed height with one allocated copy per existing row and increments the version.
    ///
    /// Already-variable mode is unchanged. The full vector allocation follows the
    /// current row count; heights are copied without normalization.
    pub fn promote_to_variable(&mut self) {
        // SPEC-HAL-312A INV-312A-VARIABLE-SWITCH (draft) describes the fixed-height copy before a per-row update.
        if let Some(h) = self.fixed_height.take() {
            self.variable_heights = vec![h; self.row_count];
            self.height_version += 1;
        }
    }

    /// Adds one row slot and increments the version.
    ///
    /// Variable mode appends `0.0`; fixed mode retains the common height.
    pub fn push(&mut self) {
        self.row_count += 1;
        if self.fixed_height.is_none() {
            self.variable_heights.push(0.0);
        }
        self.height_version += 1;
    }

    /// Adds one row slot and increments the version.
    ///
    /// Variable mode appends the supplied raw height. Fixed mode uses its existing
    /// common height and ignores this argument.
    pub fn push_with_height(&mut self, height: f32) {
        self.row_count += 1;
        if self.fixed_height.is_none() {
            self.variable_heights.push(height);
        }
        self.height_version += 1;
    }

    /// Removes the row slot at a caller-validated index and increments the version.
    ///
    /// Variable mode removes its vector element; fixed mode only reduces the count.
    ///
    /// # Panics
    ///
    /// With debug assertions enabled, an index at or beyond the row count panics.
    /// Variable-vector removal also checks bounds in every build. Release fixed
    /// mode supplies no equivalent index guard; callers must pass a valid index.
    pub fn remove(&mut self, index: usize) {
        debug_assert!(index < self.row_count, "RowHeights::remove out of bounds");
        if self.fixed_height.is_none() {
            self.variable_heights.remove(index);
        }
        self.row_count -= 1;
        self.height_version += 1;
    }

    /// Removes all row slots and variable data, retaining the current fixed/variable mode.
    ///
    /// The version increments even when already empty.
    pub fn clear(&mut self) {
        self.row_count = 0;
        self.variable_heights.clear();
        self.height_version += 1;
    }
}

impl Default for RowHeights {
    /// Creates zero rows in fixed-height mode with height `24.0` and version zero.
    fn default() -> Self {
        Self::with_fixed_height(24.0)
    }
}
