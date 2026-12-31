use crate::core::{math::Size, paint::Color};

// ============================================================================
// SPEC-HAL-086 Stage 2: Viewport-Aware Layout Protocol
// ============================================================================

/// Logical allocation and content extent reported by one widget's layout.
///
/// `size` describes the allocated outer size; `content_size` describes the
/// content extent and may exceed that allocation even without scrolling.
/// Optional viewport and visual offset values carry scroll-container output
/// for the existing layout traversal (SPEC-HAL-086 Stages 2 and 5).
///
/// These are plain reported values: constructors do not validate or clamp
/// dimensions, enable scrolling, or change input behavior. [`Default`] uses
/// [`Self::zero`]; conversion from [`Size`] uses equal allocation/content sizes
/// and no scroll fields, as does [`Self::fit`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutResult {
    /// Allocated outer size in logical units, as supplied by the layout owner.
    pub size: Size,

    /// Logical content extent, which may overflow the allocated outer size.
    pub content_size: Size,

    /// Visible logical viewport for a scroll container, or `None` when not reported.
    pub viewport_size: Option<Size>,

    /// Current visual scroll offset `(x, y)` in logical units, if reported.
    pub scroll_offset: Option<(f32, f32)>,
}

impl LayoutResult {
    /// Stores independent outer allocation and content extent, with no scroll fields.
    ///
    /// The content may exceed the allocation; neither size is validated or clamped.
    pub const fn new(size: Size, content_size: Size) -> Self {
        Self {
            size,
            content_size,
            viewport_size: None,
            scroll_offset: None,
        }
    }

    /// Reports a scroll viewport, content extent, and visual offset `(x, y)`.
    ///
    /// The viewport is also stored as the outer `size`; both optional scroll
    /// fields are populated. This only records the supplied logical values.
    pub const fn scroll(viewport_size: Size, content_size: Size, scroll_offset: (f32, f32)) -> Self {
        Self {
            size: viewport_size,
            content_size,
            viewport_size: Some(viewport_size),
            scroll_offset: Some(scroll_offset),
        }
    }

    /// Stores the same size for allocation and content, with no scroll fields.
    pub const fn fit(size: Size) -> Self {
        Self {
            size,
            content_size: size,
            viewport_size: None,
            scroll_offset: None,
        }
    }

    /// Creates zero allocation/content sizes with neither scroll field populated.
    pub const fn zero() -> Self {
        Self {
            size:          Size::zero(),
            content_size:  Size::zero(),
            viewport_size: None,
            scroll_offset: None,
        }
    }
}

impl Default for LayoutResult {
    fn default() -> Self {
        Self::zero()
    }
}

impl From<Size> for LayoutResult {
    /// Stores equal allocation/content sizes and leaves both scroll fields absent.
    fn from(size: Size) -> Self {
        Self {
            size,
            content_size: size,
            viewport_size: None,
            scroll_offset: None,
        }
    }
}

/// Inclusive logical minimum/maximum ranges passed down during layout.
///
/// Values are stored without validation: ranges may be unbounded, inverted,
/// or nonfinite. Callers must supply suitable bounds for the operation they use;
/// constructing constraints neither lays out a widget nor repairs invalid ranges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Constraints {
    /// Inclusive lower bound for logical width.
    pub min_width: f32,

    /// Inclusive upper bound for logical width.
    pub max_width: f32,

    /// Inclusive lower bound for logical height.
    pub min_height: f32,

    /// Inclusive upper bound for logical height.
    pub max_height: f32,
}

impl Constraints {
    /// Stores bounds in `(min_width, max_width, min_height, max_height)` order.
    ///
    /// No ordering, nonnegativity, or finiteness validation is performed.
    pub fn new(min_width: f32, max_width: f32, min_height: f32, max_height: f32) -> Self {
        Self {
            min_width,
            max_width,
            min_height,
            max_height,
        }
    }

    /// Sets both bounds on each axis to the supplied size component.
    pub fn tight(size: Size) -> Self {
        Self {
            min_width:  size.width,
            max_width:  size.width,
            min_height: size.height,
            max_height: size.height,
        }
    }

    /// Sets both minima to zero and the maxima to the supplied size components.
    pub fn loose(max_size: Size) -> Self {
        Self {
            min_width:  0.0,
            max_width:  max_size.width,
            min_height: 0.0,
            max_height: max_size.height,
        }
    }

    /// Creates ranges from zero to positive infinity on both axes.
    pub fn unbounded() -> Self {
        Self {
            min_width:  0.0,
            max_width:  f32::INFINITY,
            min_height: 0.0,
            max_height: f32::INFINITY,
        }
    }

    /// Clamps each size component independently with [`f32::clamp`].
    ///
    /// A NaN size component remains NaN; this operation does not repair bounds.
    ///
    /// # Panics
    ///
    /// Panics if either minimum exceeds its maximum or either bound is NaN,
    /// following `f32::clamp`.
    pub fn constrain(&self, size: Size) -> Size {
        Size {
            width:  size.width.clamp(self.min_width, self.max_width),
            height: size.height.clamp(self.min_height, self.max_height),
        }
    }

    /// Tests both components against their inclusive minimum and maximum bounds.
    ///
    /// Ordinary floating-point comparisons are used; a NaN comparison fails.
    pub fn satisfies(&self, size: Size) -> bool {
        size.width >= self.min_width && size.width <= self.max_width && size.height >= self.min_height && size.height <= self.max_height
    }

    /// Intersects these bounds with each supplied optional bound.
    ///
    /// `None` retains the corresponding bound. Minima use `max` and maxima
    /// use `min`; disjoint inputs can leave inverted ranges without validation.
    pub fn tighten(&self, min_width: Option<f32>, max_width: Option<f32>, min_height: Option<f32>, max_height: Option<f32>) -> Self {
        Self {
            min_width:  min_width.unwrap_or(self.min_width).max(self.min_width),
            max_width:  max_width.unwrap_or(self.max_width).min(self.max_width),
            min_height: min_height.unwrap_or(self.min_height).max(self.min_height),
            max_height: max_height.unwrap_or(self.max_height).min(self.max_height),
        }
    }

    /// Replaces only the width minimum with zero, retaining all other bounds.
    pub fn loosen_width(&self) -> Self {
        Self {
            min_width:  0.0,
            max_width:  self.max_width,
            min_height: self.min_height,
            max_height: self.max_height,
        }
    }

    /// Replaces only the height minimum with zero, retaining all other bounds.
    pub fn loosen_height(&self) -> Self {
        Self {
            min_width:  self.min_width,
            max_width:  self.max_width,
            min_height: 0.0,
            max_height: self.max_height,
        }
    }
}

/// Placement of children on a flex line's cross axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    /// Places children at the leading cross-axis edge.
    Start,

    /// Centers children within the line's cross-axis extent.
    Center,

    /// Places children at the trailing cross-axis edge.
    End,

    /// Requests that children fill the available cross-axis extent.
    Stretch,
}

/// Distribution of children and remaining space along a flex line's main axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Justification {
    /// Packs children against the leading main-axis edge.
    Start,

    /// Centers the packed children along the main axis.
    Center,

    /// Packs children against the trailing main-axis edge.
    End,

    /// Distributes remaining space between children, without added outer shares.
    SpaceBetween,

    /// Assigns space around children, with half-sized shares at the outer edges.
    SpaceAround,

    /// Assigns equal shares between children and at both outer edges.
    SpaceEvenly,
}

/// Stored growth, shrink, and basis parameters for a tree-owned child.
///
/// These parameters are supplied to a layout owner; construction alone does
/// not insert a widget or schedule layout. Values are not validated.
/// [`Default`] stores `grow = 0`, `shrink = 1`, and `basis = 0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlexParams {
    /// Relative weight for distributing available main-axis space.
    pub grow: f32,

    /// Relative main-axis shrink weight stored for the layout owner.
    pub shrink: f32,

    /// Logical main-axis basis supplied to the layout owner.
    pub basis: f32,
}

impl FlexParams {
    /// Stores the supplied growth weight, shrink weight, and logical basis unchanged.
    pub fn new(grow: f32, shrink: f32, basis: f32) -> Self {
        Self { grow, shrink, basis }
    }

    /// Stores a logical basis of `size` with both growth and shrink weights zero.
    pub fn fixed(size: f32) -> Self {
        Self {
            grow:   0.0,
            shrink: 0.0,
            basis:  size,
        }
    }

    /// Stores the supplied growth weight, shrink weight one, and basis zero.
    pub fn flexible(grow: f32) -> Self {
        Self { grow, shrink: 1.0, basis: 0.0 }
    }
}

impl Default for FlexParams {
    fn default() -> Self {
        Self {
            grow:   0.0,
            shrink: 1.0,
            basis:  0.0,
        }
    }
}

/// Main-axis direction for flex layout; the other dimension is the cross axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// Uses width as the main axis and height as the cross axis.
    Horizontal,

    /// Uses height as the main axis and width as the cross axis.
    Vertical,
}

/// Whether a flex layout keeps one line or may form additional lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexWrap {
    /// Keeps children on one line along the main axis.
    NoWrap,

    /// Allows new lines when children exceed the available main-axis space.
    Wrap,
}

/// Four logical side insets, stored without normalization or validation.
///
/// [`Margins`] and [`Padding`] are aliases of this same type, not distinct
/// validated wrappers. Each box-model owner decides how to apply the insets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeInsets {
    /// Inset on the top side.
    pub top: f32,

    /// Inset on the right side.
    pub right: f32,

    /// Inset on the bottom side.
    pub bottom: f32,

    /// Inset on the left side.
    pub left: f32,
}

impl EdgeInsets {
    /// Stores logical insets in `(top, right, bottom, left)` order.
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self { top, right, bottom, left }
    }

    /// Uses the same logical inset on all four sides.
    pub const fn all(value: f32) -> Self {
        Self {
            top:    value,
            right:  value,
            bottom: value,
            left:   value,
        }
    }

    /// Uses `horizontal` on left/right and `vertical` on top/bottom.
    pub const fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self {
            top:    vertical,
            right:  horizontal,
            bottom: vertical,
            left:   horizontal,
        }
    }

    /// Creates zero insets on every side.
    pub const fn zero() -> Self {
        Self {
            top:    0.0,
            right:  0.0,
            bottom: 0.0,
            left:   0.0,
        }
    }

    /// Adds the left and right insets using ordinary `f32` arithmetic.
    pub const fn horizontal(&self) -> f32 {
        self.left + self.right
    }

    /// Adds the top and bottom insets using ordinary `f32` arithmetic.
    pub const fn vertical(&self) -> f32 {
        self.top + self.bottom
    }
}

// ============================================================================
// Box Model Types (SPEC-HAL-010)
// ============================================================================

/// Alias of [`EdgeInsets`] used for external spacing around a widget.
pub type Margins = EdgeInsets;

/// Alias of [`EdgeInsets`] used for internal spacing around content.
pub type Padding = EdgeInsets;

/// Logical layout border widths and a stored paint color.
///
/// Values are not normalized. [`Default`] is zero-width and transparent, as
/// returned by [`Self::none`]; the consuming widget owns its paint policy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Borders {
    /// Logical width of the border on each side.
    pub width: EdgeInsets,

    /// Border color for the consuming widget's paint policy.
    pub color: Color,
}

impl Borders {
    /// Stores equal logical widths on all four sides and the supplied color.
    pub const fn new(width: f32, color: Color) -> Self {
        Self {
            width: EdgeInsets::all(width),
            color,
        }
    }

    /// Creates zero widths with a transparent color.
    pub const fn none() -> Self {
        Self {
            width: EdgeInsets::zero(),
            color: Color::TRANSPARENT,
        }
    }

    /// Stores equal widths and a color, with the same assignments as [`Self::new`].
    pub const fn uniform(width: f32, color: Color) -> Self {
        Self {
            width: EdgeInsets::all(width),
            color,
        }
    }
}

impl Default for Borders {
    fn default() -> Self {
        Self::none()
    }
}

/// Logical radii for the four corners of a rounded rectangle.
///
/// Values are stored without clamping or equality checks. [`Default`] uses
/// zero radii; the consuming paint owner decides how to apply them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerRadius {
    /// Radius at the top-left corner.
    pub top_left: f32,

    /// Radius at the top-right corner.
    pub top_right: f32,

    /// Radius at the bottom-right corner.
    pub bottom_right: f32,

    /// Radius at the bottom-left corner.
    pub bottom_left: f32,
}

impl CornerRadius {
    /// Stores radii in `(top_left, top_right, bottom_right, bottom_left)` order.
    pub const fn new(top_left: f32, top_right: f32, bottom_right: f32, bottom_left: f32) -> Self {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    /// Stores the same logical radius at every corner.
    pub const fn all(radius: f32) -> Self {
        Self {
            top_left:     radius,
            top_right:    radius,
            bottom_right: radius,
            bottom_left:  radius,
        }
    }

    /// Creates zero radii at every corner.
    pub const fn zero() -> Self {
        Self::all(0.0)
    }

    /// Returns only the stored top-left radius, without checking the other corners.
    pub fn uniform(&self) -> f32 {
        self.top_left
    }
}

impl Default for CornerRadius {
    fn default() -> Self {
        Self::zero()
    }
}

/// Stored logical shadow geometry and color, without normalization.
///
/// [`Default`] uses [`Self::none`]; the consuming paint owner applies these
/// values rather than this type creating a shadow or changing layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    /// Horizontal logical displacement of the shadow.
    pub offset_x: f32,

    /// Vertical logical displacement of the shadow.
    pub offset_y: f32,

    /// Logical blur radius supplied to the paint owner.
    pub blur_radius: f32,

    /// Logical spread radius supplied to the paint owner.
    pub spread_radius: f32,

    /// Shadow color, including its alpha.
    pub color: Color,
}

impl Shadow {
    /// Stores both offsets, blur radius, spread radius, and color unchanged.
    pub const fn new(offset_x: f32, offset_y: f32, blur_radius: f32, spread_radius: f32, color: Color) -> Self {
        Self {
            offset_x,
            offset_y,
            blur_radius,
            spread_radius,
            color,
        }
    }

    /// Creates zero offsets/radii and a transparent color.
    pub const fn none() -> Self {
        Self {
            offset_x:      0.0,
            offset_y:      0.0,
            blur_radius:   0.0,
            spread_radius: 0.0,
            color:         Color::TRANSPARENT,
        }
    }
}

impl Default for Shadow {
    fn default() -> Self {
        Self::none()
    }
}

/// Logical outer size and content origin produced by [`compute_box_model`].
#[derive(Debug, Clone, Copy)]
pub struct BoxModelResult {
    /// Content size plus margin, border-width, and padding sums on both axes.
    pub size: Size,

    /// Content origin `(x, y)` relative to the widget origin, in logical units.
    pub content_offset: (f32, f32),
}

/// Adds logical margin, border widths, and padding around a content size.
///
/// The content origin is the sum of the left insets and the sum of the top
/// insets. Outer width/height add the corresponding opposing-side sums to the
/// content dimensions. Border color does not affect the calculation.
///
/// Ordinary `f32` arithmetic is used without validation or clamping; this
/// computes values only and does not position a tree child or invalidate layout.
pub fn compute_box_model(content_size: Size, margin: Margins, border: Borders, padding: Padding) -> BoxModelResult {
    // Content offset from widget origin
    let content_x = margin.left + border.width.left + padding.left;
    let content_y = margin.top + border.width.top + padding.top;

    // Total horizontal space
    let total_horizontal = margin.horizontal() + border.width.horizontal() + padding.horizontal();
    // Total vertical space
    let total_vertical = margin.vertical() + border.width.vertical() + padding.vertical();

    BoxModelResult {
        size:           Size::new(content_size.width + total_horizontal, content_size.height + total_vertical),
        content_offset: (content_x, content_y),
    }
}

/// Subtracts logical margin, border-width, and padding sums from each axis's bounds.
///
/// Each resulting minimum and maximum is floored at zero with `f32::max`.
/// This computes child-space bounds, not a general validator: it does not
/// otherwise repair inverted ranges or establish finite inputs.
pub fn shrink_constraints(constraints: Constraints, margin: Margins, border: Borders, padding: Padding) -> Constraints {
    let total_horizontal = margin.horizontal() + border.width.horizontal() + padding.horizontal();
    let total_vertical = margin.vertical() + border.width.vertical() + padding.vertical();

    Constraints::new(
        (constraints.min_width - total_horizontal).max(0.0),
        (constraints.max_width - total_horizontal).max(0.0),
        (constraints.min_height - total_vertical).max(0.0),
        (constraints.max_height - total_vertical).max(0.0),
    )
}

/// Natural logical width and body-facing gap for one owned label or value part.
///
/// The participating control measures its part and reports finite nonnegative
/// requirements through the explicit local parts protocol. This value owns no
/// text, editor, focus, callback, or measurement engine and performs no validation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlPartRequirement {
    /// Natural logical width of the owned part, excluding its gap.
    pub width: f32,

    /// Logical gap on the side of this part facing the body, separate from its width.
    pub gap: f32,
}

/// Explicit order of the two optional parts to the right of an aligned body.
///
/// This selects only the local group's column assignment; it changes no control
/// ownership, value, or input behavior. Leading parts keep their existing order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControlTrailingOrder {
    /// Default trailing assignment: body, label, value.
    #[default]
    LabelThenValue,

    /// Opt-in: body, value, label.
    ValueThenLabel,
}

/// Optional owned label/value requirements on one side of a control body.
///
/// `None` means no owned part; a present zero-width part still belongs to the
/// control and may reserve a gap. [`Default`] has neither part. The local layout
/// owner assigns slots without taking ownership of text or editors.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ControlSideRequirements {
    /// Natural requirements for an owned caption, or `None` when absent.
    pub label: Option<ControlPartRequirement>,

    /// Natural requirements for an owned value part, or `None` when absent.
    pub value: Option<ControlPartRequirement>,
}

impl ControlSideRequirements {
    /// Sums each present part's width plus its gap in logical units.
    ///
    /// Missing parts contribute nothing. This uses ordinary `f32` addition and
    /// does not validate metrics or assign any columns.
    pub fn width(self) -> f32 {
        [self.label, self.value].into_iter().flatten().map(|p| p.width + p.gap).sum()
    }

    pub(crate) fn include(&mut self, other: Self) {
        fn merge(a: &mut Option<ControlPartRequirement>, b: Option<ControlPartRequirement>) {
            if let Some(b) = b {
                *a = Some(a.map_or(b, |a| ControlPartRequirement {
                    width: a.width.max(b.width),
                    gap:   a.gap.max(b.gap),
                }));
            }
        }

        merge(&mut self.label, other.label);
        merge(&mut self.value, other.value);
    }
}

/// Value-only natural requirements reported by one explicitly participating control.
///
/// The current scoped layout owner combines finite nonnegative requirements and
/// assigns columns. These values neither register participation nor own text,
/// editors, focus, callbacks, clipping, or retained caches. Nested participation
/// requires the existing explicit forwarding path; it is not inherited.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlPartsRequirements {
    /// Natural requirements for owned parts before the body.
    pub leading: ControlSideRequirements,

    /// Natural requirements for owned parts after the body.
    pub trailing: ControlSideRequirements,

    /// Natural logical body width before shared column assignment.
    pub body_width: f32,

    /// Natural logical height of the participating row.
    pub height: f32,
}

impl ControlPartsRequirements {
    pub(crate) fn validate(self) {
        for n in [self.body_width, self.height].into_iter().chain(
            [self.leading.label, self.leading.value, self.trailing.label, self.trailing.value]
                .into_iter()
                .flatten()
                .flat_map(|p| [p.width, p.gap]),
        ) {
            assert!(n.is_finite() && n >= 0.0, "control alignment requires finite nonnegative metrics");
        }
    }
}

/// Horizontal logical slot relative to the participating row's origin.
///
/// No absolute position or device scale is carried. A reserved column may be
/// wider than the control's actual part; the value grants no input ownership.
/// [`Default`] has zero start and width.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ControlPartInterval {
    /// Logical horizontal offset of the slot's leading edge within the row.
    pub start: f32,

    /// Reserved logical width of the slot.
    pub width: f32,
}

/// Assigned logical columns shared by the current local group's explicit participants.
///
/// Named intervals record the owner's leading slots, selected trailing order,
/// and reserves for optional parts. Each control still owns its natural
/// text/editor width and actual geometry. These values carry no widget,
/// membership, focus, clipping, callback, or cache ownership and do not establish
/// window-wide alignment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlPartColumns {
    /// Shared interval for the control body.
    pub body: ControlPartInterval,

    /// Reserved caption interval before the body.
    pub leading_label: ControlPartInterval,

    /// Reserved value interval before the body.
    pub leading_value: ControlPartInterval,

    /// Reserved caption interval after the body, in the selected trailing order.
    pub trailing_label: ControlPartInterval,

    /// Reserved value interval after the body, in the selected trailing order.
    pub trailing_value: ControlPartInterval,
}

impl ControlPartColumns {
    pub(crate) fn new(width: f32, leading: ControlSideRequirements, trailing: ControlSideRequirements) -> Self {
        Self::with_trailing_order(width, leading, trailing, ControlTrailingOrder::default())
    }

    pub(crate) fn with_trailing_order(width: f32, leading: ControlSideRequirements, trailing: ControlSideRequirements, order: ControlTrailingOrder) -> Self {
        // Leading value and label slots advance toward the body.
        let mut x = 0.0;
        let mut next = |p: Option<ControlPartRequirement>, before: bool| {
            let p = p.unwrap_or(ControlPartRequirement { width: 0.0, gap: 0.0 });

            if before {
                x += p.gap;
            }

            let slot = ControlPartInterval { start: x, width: p.width };
            x += p.width;

            if !before {
                x += p.gap;
            }

            slot
        };

        let leading_value = next(leading.value, false);
        let leading_label = next(leading.label, false);

        let body = ControlPartInterval {
            start: x,
            width: (width - leading.width() - trailing.width()).max(0.0),
        };
        x += body.width;

        // Trailing gaps face the body; their slots follow the selected order.
        let mut next = |p: Option<ControlPartRequirement>| {
            let p = p.unwrap_or(ControlPartRequirement { width: 0.0, gap: 0.0 });
            x += p.gap;
            let slot = ControlPartInterval { start: x, width: p.width };
            x += p.width;
            slot
        };

        let (trailing_label, trailing_value) = match order {
            ControlTrailingOrder::LabelThenValue => {
                let label = next(trailing.label);
                (label, next(trailing.value))
            }
            ControlTrailingOrder::ValueThenLabel => {
                let value = next(trailing.value);
                (next(trailing.label), value)
            }
        };

        Self {
            body,
            leading_label,
            leading_value,
            trailing_label,
            trailing_value,
        }
    }

    pub(crate) fn content_width(self) -> f32 {
        [self.body, self.leading_label, self.leading_value, self.trailing_label, self.trailing_value]
            .into_iter()
            .map(|slot| slot.start + slot.width)
            .fold(0.0, f32::max)
    }
}

/// Scoped opt-in request for the current Layout owner; never inherited implicitly.
///
/// This value-only protocol asks the actual control to report natural parts or
/// consume assigned logical columns. It does not measure text itself, transfer
/// editor/input ownership, or enroll arbitrary descendants automatically.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlPartsRequest {
    /// Requests the control's natural body/side-part requirements for this scope.
    Measure,

    /// Supplies the current owner's assigned logical columns for arrangement.
    Arrange(ControlPartColumns),
}

#[derive(Debug, Default)]
pub(crate) struct ControlPartsLayoutCache {
    pub owner:            Option<crate::utils::id::WidgetInternalId>,
    pub natural:          Option<ControlPartsRequirements>,
    pub ordinary_natural: Option<LayoutResult>,
    pub arranged:         Option<(Constraints, ControlPartColumns, LayoutResult)>,
}

/// Layout-published geometry of the parts still owned by one control.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ResolvedControlParts {
    pub body:  crate::core::math::RectF,
    pub label: Option<crate::core::math::RectF>,
    pub value: Option<crate::core::math::RectF>,
}

impl ControlPartColumns {
    pub(crate) fn resolve(self, req: ControlPartsRequirements, height: f32) -> ResolvedControlParts {
        use crate::core::math::RectF;
        let label = req
            .leading
            .label
            .map(|p| RectF::new(self.leading_label.start, 0.0, p.width, height))
            .or_else(|| req.trailing.label.map(|p| RectF::new(self.trailing_label.start, 0.0, p.width, height)));

        let value = req
            .leading
            .value
            .map(|p| RectF::new(self.leading_value.start, 0.0, p.width, height))
            .or_else(|| {
                req.trailing
                    .value
                    .map(|p| RectF::new(self.trailing_value.start + self.trailing_value.width - p.width, 0.0, p.width, height))
            });

        ResolvedControlParts {
            body: RectF::new(self.body.start, 0.0, self.body.width, height),
            label,
            value,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constraints_constrain() {
        let c = Constraints::new(50.0, 200.0, 50.0, 200.0);
        assert_eq!(c.constrain(Size::new(100.0, 100.0)), Size::new(100.0, 100.0));
        assert_eq!(c.constrain(Size::new(10.0, 10.0)), Size::new(50.0, 50.0));
        assert_eq!(c.constrain(Size::new(300.0, 300.0)), Size::new(200.0, 200.0));
    }
}
