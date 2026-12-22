//! Geometry selection among retained direct children using an externally shared index.
//!
//! [`TabSwitcher`] samples an ordinary `Rc<Cell<usize>>` during layout. It clamps
//! that read to the last existing child without writing the clamped value back.
//! The selected child receives incoming constraints; every other child still
//! receives a tight-zero layout pass and a zero rectangle.
//!
//! A caller changing the shared index must arrange ordinary owner invalidation
//! for another layout. The cell is not observed automatically. This helper
//! selects geometry; it does not remove branches or retire their focus/capture.

use std::{cell::Cell, rc::Rc};

use crate::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};

/// Retained content multiplexer with externally owned selection.
///
/// An empty child list reports zero size. Otherwise the sampled index selects
/// one child, clamped to the last position. No tab controls or child widgets are
/// created here; the owning tree installs children and performs ordinary routing.
pub struct TabSwitcher {
    /// Stable identity of this geometry helper.
    id: WidgetInternalId,

    /// Plain shared selection sampled at each layout, without automatic invalidation.
    active: Rc<Cell<usize>>,
}

impl TabSwitcher {
    /// Stores an owned cloneable index handle without reading it or installing children.
    ///
    /// The caller controls the cell's value and must arrange ordinary layout
    /// invalidation after an external selection change.
    pub fn new(active: Rc<Cell<usize>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            active,
        }
    }
}

impl WidgetDowncast for TabSwitcher {
    /// Provides immutable downcasting to this geometry helper.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Provides mutable downcasting without changing the external selection owner.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TabSwitcher {
    /// Lays out the selected child normally and all others with tight-zero constraints.
    ///
    /// Samples and clamps selection without writeback. Empty children return zero;
    /// the chosen child's returned size becomes this helper's fitted size.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        if children.is_empty() {
            return LayoutResult::fit(Size::zero());
        }

        let target = self.active.get().min(children.len() - 1);
        let zero_constraints = Constraints::tight(Size::zero());
        let mut active_size = Size::zero();

        for (i, &child_id) in children.iter().enumerate() {
            if i == target {
                let size = cx.layout_child(child_id, constraints);
                cx.set_child_rect(child_id, RectF::new(0.0, 0.0, size.width, size.height));
                active_size = size;
            } else {
                let _ = cx.layout_child(child_id, zero_constraints);
                cx.set_child_rect(child_id, RectF::zero());
            }
        }

        LayoutResult::fit(active_size)
    }

    /// Adds no own primitives; ordinary child painting remains framework-owned.
    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // No own visuals; the framework paints children.
    }

    /// Returns the stable identity of this helper.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Keeps the multiplexer itself out of hit testing.
    fn hit_testable(&self) -> bool {
        false
    }

    /// Identifies this helper in widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "TabSwitcher"
    }
}
