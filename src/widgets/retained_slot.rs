//! Passive single-child presence under HAL-126's retained-branch contract.
//!
//! The caller owns a pure visibility decision and ordinary Layout invalidation.
//! The same read excludes a hidden branch from focus and from layout. This widget
//! paints no surface and owns no input, selection, scrolling or expansion.
//!
//! ```
//! use std::{cell::Cell, rc::Rc};
//! use halcyon::{core::{composition::{mount, widget}, widget_tree::WidgetTree}, widgets::{label::Label, retained_slot::RetainedSlot}};
//!
//! let visible = Rc::new(Cell::new(true));
//! let read = visible.clone();
//! let mut tree = WidgetTree::new();
//! let root = tree.create_root(Box::new(RetainedSlot::new().with_visibility(move || read.get())), None, 0);
//! let child = mount(&mut tree, root, widget(Label::new("Retained notes"))).unwrap();
//! visible.set(false);
//! tree.mark_layout_dirty(root);
//! ```

use crate::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};

/// A passive retained slot for one separately mounted content root.
///
/// Present content receives the offered constraints unchanged. Hidden content is
/// laid out at tight zero, with zero extent and an empty clip. Parent minimums
/// remain independent. Scrolling alone does not hide a structurally present child.
pub struct RetainedSlot {
    id:         WidgetInternalId,
    visibility: Option<Box<dyn Fn() -> bool>>,
    empty:      bool,
}

impl RetainedSlot {
    /// Create an initially empty, present slot with a fresh identity.
    pub fn new() -> Self {
        Self {
            id:         WidgetInternalId::new(),
            visibility: None,
            empty:      true,
        }
    }

    /// Supply the owner's pure, synchronous retained-presence read.
    ///
    /// The caller invalidates Layout when its answer changes. It must not borrow
    /// the widget tree, mutate state or perform effects during the read.
    pub fn with_visibility(mut self, read: impl Fn() -> bool + 'static) -> Self {
        self.visibility = Some(Box::new(read));
        self
    }

    fn present(&self) -> bool {
        self.visibility.as_ref().is_none_or(|read| read())
    }
}

impl Default for RetainedSlot {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for RetainedSlot {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for RetainedSlot {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn focus_branch_visible(&self) -> bool {
        self.present()
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert!(children.len() <= 1, "RetainedSlot accepts one content root");

        let measuring = cx.control_parts_request() == Some(crate::core::layout::ControlPartsRequest::Measure);
        let hidden = !self.present() || constraints.max_width <= 0.0 || constraints.max_height <= 0.0;

        let Some(&child) = children.first() else {
            self.empty = true;

            if measuring {
                cx.report_control_parts(empty_parts());
            }

            return LayoutResult::new(constraints.constrain(Size::zero()), Size::zero());
        };

        if hidden {
            // A hidden probe reports no parts without visiting the retained child.
            if measuring {
                cx.report_control_parts(empty_parts());
                return LayoutResult::fit(Size::zero());
            }

            // Allocation keeps the child mounted while clearing its geometry.
            cx.layout_child(child, Constraints::tight(Size::zero()));
            cx.set_child_rect(child, RectF::zero());
            self.empty = true;

            return LayoutResult::new(constraints.constrain(Size::zero()), Size::zero());
        }

        let result = cx.forward_control_parts(child, constraints);
        self.empty = result.size.width <= 0.0 || result.size.height <= 0.0;
        cx.set_child_rect(child, if self.empty { RectF::zero() } else { RectF::new(0.0, 0.0, result.size.width, result.size.height) });

        LayoutResult::new(result.size, if self.empty { Size::zero() } else { result.content_size })
    }

    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}

    fn clip_bounds(&self) -> Option<RectF> {
        self.empty.then_some(RectF::zero())
    }

    fn debug_type_name(&self) -> &'static str {
        "RetainedSlot"
    }
}

fn empty_parts() -> crate::core::layout::ControlPartsRequirements {
    crate::core::layout::ControlPartsRequirements {
        leading:    Default::default(),
        trailing:   Default::default(),
        body_width: 0.0,
        height:     0.0,
    }
}

#[cfg(test)]
mod tests;
