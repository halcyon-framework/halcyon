//! HAL-131C §L: immutable complete identity and finite uniform geometry.

use super::{InputProjectionEntry, LogicalItemId};
use crate::core::math::RectF;
use std::{collections::HashMap, sync::Arc};

/// A refused uniform declaration leaves the current snapshot unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UniformProjectionError {
    /// Full logical identities must be unique.
    #[error("duplicate logical identity in uniform projection")]
    DuplicateIdentity,

    /// Uniform bounds and their complete extent must be finite and representable.
    #[error("invalid uniform projection geometry")]
    InvalidGeometry,
}

#[derive(Debug)]
struct OrderData {
    ids:     Vec<LogicalItemId>,
    indices: HashMap<LogicalItemId, usize>,
}

/// Checked immutable full identities and their reverse index (HAL-131C §L).
///
/// Build on membership/order changes. Clones share both allocations; geometry,
/// scrolling and reading changes do not require rebuilding this data.
#[derive(Debug, Clone)]
pub struct LogicalItemOrder(Arc<OrderData>);

impl LogicalItemOrder {
    /// Copy an ordered offer, rejecting duplicate identities before publication.
    ///
    /// Consumes the iterator in its supplied order. Empty input is accepted.
    /// Returns `UniformProjectionError::DuplicateIdentity` on the first repeated ID.
    pub fn new(ids: impl IntoIterator<Item = LogicalItemId>) -> Result<Self, UniformProjectionError> {
        let mut order = Vec::new();
        let mut indices = HashMap::new();

        for id in ids {
            if indices.insert(id, order.len()).is_some() {
                return Err(UniformProjectionError::DuplicateIdentity);
            }
            order.push(id);
        }

        Ok(Self(Arc::new(OrderData { ids: order, indices })))
    }

    /// Borrow the complete frozen order, without realization or provider access.
    pub fn ids(&self) -> &[LogicalItemId] {
        &self.0.ids
    }

    /// Total logical cardinality, including all unrealized subjects.
    pub fn len(&self) -> usize {
        self.0.ids.len()
    }

    /// Whether this complete order has no subjects.
    pub fn is_empty(&self) -> bool {
        self.0.ids.is_empty()
    }

    /// Resolve an original full identity in expected constant time.
    pub fn index_of(&self, id: LogicalItemId) -> Option<usize> {
        self.0.indices.get(&id).copied()
    }

    /// Resolve the actual authored identity at an ordinal.
    pub fn id_at(&self, index: usize) -> Option<LogicalItemId> {
        self.0.ids.get(index).copied()
    }
}

/// Complete fixed-height content-space geometry over a shared logical order.
///
/// This immutable data owns no widgets, callbacks, realization or input rights.
/// Each row uses `first.y + index as f32 * first.height`, with the first row's
/// x, width and height. Both edges retain the ordinary projection hit semantics.
#[derive(Debug, Clone)]
pub struct UniformProjection {
    order: LogicalItemOrder,
    first: RectF,
}

impl UniformProjection {
    /// Validate one uniform geometry without rebuilding its shared order.
    ///
    /// Requires finite first-row coordinates and dimensions, nonnegative width
    /// and strictly positive height. The right edge and the last row's top and
    /// bottom must also be finite; these checks apply to an empty order too.
    /// Returns `UniformProjectionError::InvalidGeometry` when any check fails.
    pub fn new(order: LogicalItemOrder, first: RectF) -> Result<Self, UniformProjectionError> {
        let last_y = first.y + order.len().saturating_sub(1) as f32 * first.height;

        if ![first.x, first.y, first.width, first.height, first.right(), last_y, last_y + first.height]
            .into_iter()
            .all(f32::is_finite)
            || first.width < 0.0
            || first.height <= 0.0
        {
            return Err(UniformProjectionError::InvalidGeometry);
        }

        Ok(Self { order, first })
    }

    /// The complete shared identity declaration.
    pub fn order(&self) -> &LogicalItemOrder {
        &self.order
    }

    /// Bounds of any current logical row, including outside materialized entries.
    ///
    /// Returns `None` when the index is outside the complete order.
    pub fn bounds(&self, index: usize) -> Option<RectF> {
        self.order.id_at(index)?;
        Some(RectF::new(self.first.x, self.row_y(index), self.first.width, self.first.height))
    }

    fn row_y(&self, index: usize) -> f32 {
        self.first.y + index as f32 * self.first.height
    }

    pub(super) fn entry(&self, index: usize) -> Option<InputProjectionEntry> {
        Some(InputProjectionEntry {
            logical_id:      self.order.id_at(index)?,
            content_bounds:  self.bounds(index)?,
            realized_widget: None,
            logical_index:   index,
        })
    }

    pub(super) fn hit_index(&self, x: f32, y: f32) -> Option<usize> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }

        // Find the last row starting at or before y. This preserves reverse
        // insertion precedence even at a shared inclusive edge or rounded tops.
        let (mut low, mut high) = (0, self.order.len());
        while low < high {
            let mid = low + (high - low) / 2;
            if self.row_y(mid) <= y {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        let index = low.checked_sub(1)?;

        self.bounds(index)?.contains_point(x, y).then_some(index)
    }
}
