//! Local column alignment for explicitly marked direct control rows.
//!
//! [`ControlAlignmentGroup`] collects natural part requirements, assigns shared
//! named columns, then arranges the existing rows. Measurement and assignment
//! reuse the framework's per-node control-parts cache. Labels, values, callbacks
//! and real editor/input ownership remain with each participating control.
//!
//! Existing geometry, invalidation, theme and widget-ownership contracts
//! (SPEC-HAL-024/026/012/141) remain authoritative. `docs/CONTROL-ALIGNMENT.md`
//! is explanatory, nonbinding guidance; it does not adopt draft designs.

use crate::{
    core::{
        layout::{Constraints, ControlPartColumns, ControlSideRequirements, ControlTrailingOrder, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};

/// A local column sharing part widths among explicitly marked direct rows.
///
/// Opt a direct row in with
/// [`WidgetTree::set_control_alignment_member`](crate::core::widget_tree::WidgetTree::set_control_alignment_member).
/// Unmarked rows use ordinary measurement, and nested or independent groups do
/// not join implicitly. An explicitly marked unsupported row that does not report
/// natural parts panics during layout; this is not an arbitrary-widget adapter.
///
/// Existing horizontal Slider and linear RangeSlider participants keep ownership
/// of their labels, values and editors. A [`ControlCaption`](crate::widgets::ControlCaption)
/// can supply a right caption around one real body-only editor child; an admitted
/// [`TooltipHost`](crate::widgets::TooltipHost) forwards its actual child's parts.
/// The group owns dimensions and placement, never values, callbacks, editing,
/// focus, Capture, popup or other input state.
///
/// Loose constraints retain the natural column size; tight constraints govern the
/// allocation. Layout preserves the full logical content extent and returns an
/// allocation-sized overflow clip when needed, applied by common tree traversal.
/// It does not add scrolling or shorten content extents to hide overflow.
pub struct ControlAlignmentGroup {
    // Stable identity of this independent local group.
    id: WidgetInternalId,

    // Finite nonnegative logical gap between consecutive direct rows.
    spacing: f32,

    // Order of this group's named trailing columns, independent of leading parts.
    trailing_order: ControlTrailingOrder,

    // Allocation-sized local clip, present only when logical content overflows.
    overflow_clip:   Option<RectF>,
    caption_reserve: Option<super::form_row::FormCaptionReserve>,
    full_width_rows: bool,
}

impl ControlAlignmentGroup {
    /// Creates an empty local column with zero spacing and label-then-value order.
    ///
    /// Attach rows through the normal widget tree and explicitly mark the direct
    /// participants. The default trailing order is
    /// [`ControlTrailingOrder::LabelThenValue`]; construction adds no children and
    /// discovers no participants.
    pub fn column() -> Self {
        Self {
            id:              WidgetInternalId::new(),
            spacing:         0.0,
            trailing_order:  ControlTrailingOrder::default(),
            overflow_clip:   None,
            caption_reserve: None,
            full_width_rows: false,
        }
    }

    /// Selects the named right-side column order for this group only.
    ///
    /// The default is [`ControlTrailingOrder::LabelThenValue`]. Participants
    /// consume the assigned slots without transferring label, value or editor
    /// ownership. Leading-part order and other groups remain unchanged.
    pub fn with_trailing_order(mut self, order: ControlTrailingOrder) -> Self {
        self.trailing_order = order;
        self
    }

    /// Sets the logical vertical gap between consecutive direct rows.
    ///
    /// The default is zero; no extra gap is added before the first or after the
    /// last row.
    ///
    /// # Panics
    ///
    /// Panics if `spacing` is negative or not finite.
    pub fn with_spacing(mut self, spacing: f32) -> Self {
        assert!(spacing.is_finite() && spacing >= 0.0);
        self.spacing = spacing;
        self
    }

    /// Reserve immutable caption data using exactly the mounted Label style.
    /// Reserves are local authoring data; longer actual captions still win.
    pub fn with_caption_reserve(mut self, reserve: super::form_row::FormCaptionReserve) -> Self {
        self.caption_reserve = Some(reserve);
        self
    }

    /// Opt ordinary rows such as section bands into the full available width.
    /// This form profile retains body minima in the logical scrollable extent.
    /// The default ordinary-row measurement and placement remain unchanged.
    pub fn with_full_width_rows(mut self, enabled: bool) -> Self {
        self.full_width_rows = enabled;
        self
    }
}

impl WidgetDowncast for ControlAlignmentGroup {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ControlAlignmentGroup {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let mut leading = ControlSideRequirements::default();
        let mut trailing = ControlSideRequirements::default();
        let mut body: f32 = 0.0;
        let mut ordinary_width: f32 = 0.0;
        let mut natural_height = 0.0;
        let form_profile = self.full_width_rows || self.caption_reserve.is_some();
        let mut rows = Vec::with_capacity(children.len());
        if let Some(reserve) = &self.caption_reserve {
            leading.include(reserve.leading(cx));
        }

        // Only marked direct rows contribute parts; ordinary rows keep their size.
        for &child in children {
            let member = cx.tree.node(child).is_some_and(|n| n.control_alignment_member);
            let size = if member {
                let req = cx.measure_control_parts(child);
                leading.include(req.leading);
                trailing.include(req.trailing);
                body = body.max(req.body_width);
                Size::new(req.leading.width() + req.body_width + req.trailing.width(), req.height)
            } else {
                let size = cx.measure_control_row(child).size;
                ordinary_width = ordinary_width.max(size.width);
                size
            };

            natural_height += size.height;
            rows.push((child, member, size));
        }

        // Inter-row spacing contributes only when there are actual rows.
        let present_count = if form_profile {
            rows.iter().filter(|(_, _, size)| *size != Size::zero()).count()
        } else {
            rows.len()
        };
        if present_count > 0 {
            natural_height += self.spacing * (present_count - 1) as f32;
        }

        let natural_width = ordinary_width.max(leading.width() + body + trailing.width());

        // Parent constraints govern allocation; named side parts keep their extents.
        let size = constraints.constrain(Size::new(natural_width, natural_height));
        let logical_width = if form_profile { size.width.max(natural_width) } else { size.width };
        let columns = ControlPartColumns::with_trailing_order(logical_width, leading, trailing, self.trailing_order);

        let mut y = 0.0;
        let mut content_width: f32 = columns.content_width();

        // Arrange current rows using shared columns only for explicit members.
        for (child, member, natural) in rows {
            if form_profile && natural == Size::zero() {
                cx.layout_child(child, Constraints::tight(Size::zero()));
                cx.set_child_rect(child, RectF::zero());
                continue;
            }
            let result = if member {
                cx.arrange_control_parts(child, Constraints::tight(Size::new(logical_width, natural.height)), columns)
            } else {
                let width = if self.full_width_rows { logical_width } else { natural.width.min(size.width) };
                let child_size = cx.layout_child(child, Constraints::tight(Size::new(width, natural.height)));
                LayoutResult::new(child_size, cx.tree.get_content_size(child).unwrap_or(child_size))
            };

            cx.set_child_rect(child, RectF::new(0.0, y, result.size.width, result.size.height));
            content_width = content_width.max(result.content_size.width);
            y += result.content_size.height.max(result.size.height) + self.spacing;
        }

        // Preserve overflowing logical extent separately from the traversal clip.
        let content_height = if present_count == 0 { 0.0 } else { y - self.spacing };
        let content = Size::new(content_width.max(size.width), content_height.max(size.height));
        self.overflow_clip = (content.width > size.width || content.height > size.height).then_some(RectF::new(0.0, 0.0, size.width, size.height));

        LayoutResult::new(size, content)
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn clip_bounds(&self) -> Option<RectF> {
        self.overflow_clip
    }

    fn debug_type_name(&self) -> &'static str {
        "ControlAlignmentGroup"
    }
}
