//! Leading captions and real body roots, arranged by the existing ControlParts owner.

pub use super::label::{FormCaptionError, FormCaptionStyle};
use crate::{
    core::{
        layout::{
            Constraints, ControlPartColumns, ControlPartRequirement, ControlPartsRequest, ControlPartsRequirements, ControlSideRequirements, LayoutResult,
        },
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};
use std::sync::Arc;

/// Validated text and the ordinary Label style used by both rows and reserves.
#[derive(Clone, Debug, PartialEq)]
pub struct FormCaption {
    text:  String,
    style: FormCaptionStyle,
}

impl FormCaption {
    /// Store a single-line caption without constructing a measurement widget.
    pub fn new(text: impl Into<String>) -> Result<Self, FormCaptionError> {
        let text = text.into();
        super::label::form_caption::validate(&text)?;
        Ok(Self {
            text,
            style: FormCaptionStyle::default(),
        })
    }

    /// Use the same immutable style for this caption and any declared reserve.
    pub fn with_style(mut self, style: FormCaptionStyle) -> Self {
        self.style = style;
        self
    }

    /// The authored caption, before clipping.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn into_label(self) -> super::label::Label {
        self.style.label(self.text)
    }
}

impl TryFrom<&str> for FormCaption {
    type Error = FormCaptionError;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

impl TryFrom<String> for FormCaption {
    type Error = FormCaptionError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

/// Shared immutable authoring data for stable leading columns in separate groups.
#[derive(Clone, Debug)]
pub struct FormCaptionReserve {
    captions: Arc<[String]>,
    style:    FormCaptionStyle,
    inset:    f32,
    gap:      f32,
}

impl FormCaptionReserve {
    /// Validate the complete reserve before retaining it. No widget is created.
    pub fn new<I, S>(captions: I, style: FormCaptionStyle) -> Result<Self, FormCaptionError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let captions: Vec<String> = captions.into_iter().map(Into::into).collect();

        for caption in &captions {
            super::label::form_caption::validate(caption)?;
        }

        Ok(Self {
            captions: captions.into(),
            style,
            inset: 12.0,
            gap: 10.0,
        })
    }

    /// Match an explicitly authored leading inset and caption gap.
    pub fn with_spacing(mut self, inset: f32, gap: f32) -> Result<Self, FormCaptionError> {
        metric(inset)?;
        metric(gap)?;
        self.inset = inset;
        self.gap = gap;
        Ok(self)
    }

    pub(crate) fn leading(&self, cx: &mut LayoutContext) -> ControlSideRequirements {
        if self.captions.is_empty() {
            return ControlSideRequirements::default();
        }

        // The reserve follows the current caption style, theme and text engine,
        // rather than sharing a measured width across independent layouts.
        let width = self
            .captions
            .iter()
            .map(|text| self.style.measure(text, cx.theme, cx.text_engine).width)
            .fold(0.0, f32::max);

        ControlSideRequirements {
            label: Some(ControlPartRequirement {
                width: self.inset + width,
                gap:   if width > 0.0 { self.gap } else { 0.0 },
            }),
            value: None,
        }
    }
}

fn metric(value: f32) -> Result<(), FormCaptionError> {
    if value.is_finite() && value >= 0.0 { Ok(()) } else { Err(FormCaptionError::Metric) }
}

/// Passive leading-caption layout for exactly one real Label and one body root.
///
/// Prefer [`form_row`](crate::core::composition::form_row), which guards child
/// construction and preserves the body's exact typed output. Mark rows or their
/// retained slots as direct members of a ControlAlignmentGroup. The row does not
/// own input, values, editing, rendering, focus or popup policy.
pub struct FormRow {
    id:       WidgetInternalId,
    body_min: f32,
    row_min:  f32,
    vertical: f32,
    inset:    f32,
    gap:      f32,
    overflow: Option<RectF>,
}

impl Default for FormRow {
    fn default() -> Self {
        Self::new()
    }
}

impl FormRow {
    /// Regular stock insets: 12 per side, 10 caption gap, 3 vertical breathing room.
    pub fn new() -> Self {
        Self {
            id:       WidgetInternalId::new(),
            body_min: 0.0,
            row_min:  0.0,
            vertical: 3.0,
            inset:    12.0,
            gap:      10.0,
            overflow: None,
        }
    }

    /// Declare a true finite minimum for the real body, excluding the side inset.
    pub fn with_body_minimum(mut self, width: f32) -> Result<Self, FormCaptionError> {
        metric(width)?;
        self.body_min = width;
        Ok(self)
    }

    /// Declare a minimum total row height, not a preferred editor width.
    pub fn with_minimum_height(mut self, height: f32) -> Result<Self, FormCaptionError> {
        metric(height)?;
        self.row_min = height;
        Ok(self)
    }

    /// Author finite vertical breathing room around the stock control height.
    pub fn with_vertical_padding(mut self, padding: f32) -> Result<Self, FormCaptionError> {
        metric(padding)?;
        self.vertical = padding;
        Ok(self)
    }

    /// Author the ordinary symmetric side inset and the gap after the caption.
    pub fn with_spacing(mut self, inset: f32, gap: f32) -> Result<Self, FormCaptionError> {
        metric(inset)?;
        metric(gap)?;
        self.inset = inset;
        self.gap = gap;
        Ok(self)
    }
}

impl WidgetDowncast for FormRow {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for FormRow {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert_eq!(children.len(), 2, "FormRow requires one Label and one body root");
        assert!(cx.tree.node(children[0]).is_some_and(|node| node.widget().as_any().is::<super::label::Label>()), "FormRow caption must be a Label");

        let label = cx.layout_child(children[0], Constraints::unbounded());
        let default_body = if self.row_min == 0.0 { cx.theme.geometry.text_field.height } else { 0.0 };
        let height = self.row_min.max(label.height.max(default_body) + self.vertical * 2.0);
        let req = ControlPartsRequirements {
            leading: ControlSideRequirements {
                label: Some(ControlPartRequirement {
                    width: self.inset + label.width,
                    gap:   if label.width > 0.0 { self.gap } else { 0.0 },
                }),
                value: None,
            },
            trailing: ControlSideRequirements::default(),
            body_width: self.body_min + self.inset,
            height,
        };
        let natural = Size::new(req.leading.width() + req.body_width, height);

        // Measure reports the caption and body requirements before assigning
        // any allocation to the real body.
        if cx.control_parts_request() == Some(ControlPartsRequest::Measure) {
            cx.report_control_parts(req);
            return LayoutResult::fit(natural);
        }

        // Arrange consumes the group's columns, or resolves local columns when
        // this row has no scoped assignment.
        let size = constraints.constrain(natural);
        let columns = match cx.control_parts_request() {
            Some(ControlPartsRequest::Arrange(columns)) => columns,
            _ => ControlPartColumns::new(size.width.max(natural.width), req.leading, req.trailing),
        };

        let empty = size.width <= 0.0 || size.height <= 0.0;
        let body_width = if empty { 0.0 } else { (columns.body.width - self.inset).max(self.body_min) };
        let body_height = if empty { 0.0 } else { (size.height - self.vertical * 2.0).max(0.0) };
        let body = cx.layout_child_full(children[1], Constraints::tight(Size::new(body_width, body_height)));

        cx.set_child_rect(
            children[0],
            if empty {
                RectF::zero()
            } else {
                RectF::new(self.inset, (size.height - label.height).max(0.0) * 0.5, label.width, label.height)
            },
        );
        cx.set_child_rect(
            children[1],
            if empty {
                RectF::zero()
            } else {
                RectF::new(columns.body.start, self.vertical, body.size.width, body.size.height)
            },
        );

        let content = if empty {
            Size::zero()
        } else {
            Size::new(
                size.width.max(columns.body.start + body.content_size.width + self.inset),
                size.height.max(body.content_size.height + self.vertical * 2.0),
            )
        };
        self.overflow = (content.width > size.width || content.height > size.height).then_some(RectF::new(0.0, 0.0, size.width, size.height));

        LayoutResult::new(size, content)
    }

    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}

    fn clip_bounds(&self) -> Option<RectF> {
        self.overflow
    }

    fn debug_type_name(&self) -> &'static str {
        "FormRow"
    }
}
