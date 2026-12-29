//! Right captions for real tree-owned body-only controls in local alignment.
//!
//! [`ControlCaption`] measures its own caption and places one actual child through
//! the existing local control-parts protocol. The containing
//! [`ControlAlignmentGroup`](crate::widgets::ControlAlignmentGroup) shares named
//! column dimensions only for explicitly marked direct rows. Child painting,
//! editing, focus, Capture and popup routing remain with the normal widget tree.
//!
//! Existing geometry, invalidation, theme and widget-ownership contracts
//! (SPEC-HAL-024/026/012/141) remain authoritative. `docs/CONTROL-ALIGNMENT.md`
//! provides explanatory, nonbinding composition guidance.

use crate::{
    core::{
        layout::{
            Constraints, ControlPartColumns, ControlPartRequirement, ControlPartsRequest, ControlPartsRequirements, ControlSideRequirements, LayoutResult,
        },
        math::{RectF, Size},
        paint::LAYER_CONTENT,
        text_engine::compute_control_text_baseline_y,
        widget::{LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};

/// A right-caption layout host for one real tree-owned body-only control.
///
/// Attach the control as this host's one actual child. To join a containing local
/// group, mark this row with
/// [`WidgetTree::set_control_alignment_member`](crate::core::widget_tree::WidgetTree::set_control_alignment_member).
/// If the row is wrapped in a [`TooltipHost`](crate::widgets::TooltipHost), mark
/// that host instead. Construction stores the caption without attaching a child.
///
/// Layout requires exactly one child that reports body-only control parts, with
/// no leading or trailing label/value requirements. Existing body-only children
/// include [`TextField`](crate::widgets::text_field::TextField) and
/// [`ComboBox`](crate::widgets::ComboBox). A child-count or parts-contract violation
/// panics during layout, rather than being validated by [`Self::new`].
///
/// The child retains its real identity, rendering, editing, hit, focus, Capture
/// and popup ownership. This host paints only its theme-measured caption and is
/// not an input target. Constraints govern the allocated size; the full logical
/// content extent is retained, with a conditional allocation-sized overflow clip
/// applied by ordinary tree traversal.
pub struct ControlCaption {
    // Stable identity of the caption host, independent of its real child.
    id: WidgetInternalId,

    // Verbatim caption measured and shaped with the current theme typography.
    caption: String,

    // Caption origin in local logical coordinates, settled during Layout.
    text_origin: (f32, f32),

    // Allocation-sized local clip, present only when logical content overflows.
    overflow_clip: Option<RectF>,
}

impl ControlCaption {
    /// Stores a verbatim caption for a subsequently attached body-only child.
    ///
    /// This does not create, attach or validate a child. Attach exactly one real
    /// control through the normal widget tree; its count and body-only parts are
    /// checked when this host is laid out.
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            id:            WidgetInternalId::new(),
            caption:       caption.into(),
            text_origin:   (0.0, 0.0),
            overflow_clip: None,
        }
    }

    /// Replaces the caption and requests Layout only when its text bytes differ.
    ///
    /// Equal text is a no-op. A change uses [`UpdateContext::invalidate_layout`]
    /// so the next layout can remeasure the caption and shared columns; it does
    /// not replace the child or change that child's editing state or identity.
    pub fn set_caption(&mut self, caption: impl Into<String>, cx: &mut UpdateContext) {
        let caption = caption.into();

        if self.caption != caption {
            self.caption = caption;
            cx.invalidate_layout();
        }
    }
}

impl WidgetDowncast for ControlCaption {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ControlCaption {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        // The editor remains one real tree child; the caption never embeds it.
        assert_eq!(children.len(), 1, "ControlCaption requires one real control child");

        let child = children[0];
        let body = cx.measure_control_parts(child);

        // Both sides must be empty so adding the caption discards no child-owned
        // label or value part. The existing parts owner validates the body reply.
        assert_eq!(body.leading, ControlSideRequirements::default(), "ControlCaption requires a body-only child");
        assert_eq!(body.trailing, ControlSideRequirements::default(), "ControlCaption requires a body-only child");

        // Natural requirements use this caption's theme metrics and the real body.
        let font_size = cx.theme.typography.font_size;
        let font = cx.theme.ui_body(font_size);
        let caption = font.shape(cx.text_engine, &self.caption);
        let metrics = font.run_metrics(cx.text_engine, &caption, None).expect("control caption metrics");
        let req = ControlPartsRequirements {
            leading:    ControlSideRequirements::default(),
            trailing:   ControlSideRequirements {
                label: Some(ControlPartRequirement {
                    width: caption.width,
                    gap:   cx.theme.geometry.slider.label_gap,
                }),
                value: None,
            },
            body_width: body.body_width,
            height:     body.height.max(metrics.line_height),
        };
        let natural = Size::new(req.body_width + req.trailing.width(), req.height);

        if cx.control_parts_request() == Some(ControlPartsRequest::Measure) {
            cx.report_control_parts(req);
            return LayoutResult::fit(natural);
        }

        // Use the group's named slots when assigned, otherwise local columns.
        let size = constraints.constrain(natural);
        let columns = match cx.control_parts_request() {
            Some(ControlPartsRequest::Arrange(columns)) => columns,
            _ => ControlPartColumns::new(size.width, req.leading, req.trailing),
        };
        let logical_height = size.height.max(req.height);

        // Arrange the actual child before publishing its normal tree rectangle.
        let child_result = cx.arrange_control_parts(
            child,
            Constraints::tight(Size::new(columns.body.width, logical_height)),
            ControlPartColumns::new(columns.body.width, body.leading, body.trailing),
        );
        cx.set_child_rect(child, RectF::new(columns.body.start, 0.0, child_result.size.width, child_result.size.height));

        let baseline = compute_control_text_baseline_y(logical_height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset);
        self.text_origin = (columns.trailing_label.start, baseline - metrics.ascent);

        // Retain full logical content while traversal clips overflowing allocation.
        let content = Size::new(
            columns
                .content_width()
                .max(columns.body.start + child_result.content_size.width)
                .max(size.width),
            logical_height.max(child_result.content_size.height),
        );
        self.overflow_clip = (content.width > size.width || content.height > size.height).then_some(RectF::new(0.0, 0.0, size.width, size.height));

        LayoutResult::new(size, content)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let run = cx.theme.ui_body(cx.theme.typography.font_size).shape(cx.text_engine, &self.caption);
        cx.text_engine
            .draw(&run, rect.x + self.text_origin.0, rect.y + self.text_origin.1, cx.theme.field_caption_color(false), LAYER_CONTENT, cx.scene);
    }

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
        "ControlCaption"
    }
}
