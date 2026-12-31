// Flex layout widgets (FlexRow / FlexColumn)
//
// INV-FLEX-MEASURE-UNBOUNDED keeps natural measurement separate from allocation.
// In non-wrapping Flex, a child can request a viewport constraint for its probe
// (SPEC-PM-005 §7).

mod message_band;
mod surface;
pub use crate::core::theme::MessageBandStyle;
use surface::FlexTreatment;
pub use surface::{SurfaceEdge, SurfaceRole, SurfaceTreatment};

use crate::{
    core::{
        layout::{Alignment, Axis, Borders, Constraints, EdgeInsets, FlexWrap, Justification, LayoutResult, Margins, compute_box_model, shrink_constraints},
        math::{RectF, Size},
        paint::Color,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};

/// Arranges tree-owned children along a horizontal or vertical main axis.
///
/// Use [`Self::row`] or [`Self::column`] to select the axis. Padding and
/// spacing are logical dimensions; each child's flex parameters control its
/// share of available space. Alignment positions children on the cross axis, while
/// justification distributes children along the main axis.
pub struct Flex {
    id:                  WidgetInternalId,
    axis:                Axis,
    padding:             EdgeInsets,
    scrollbar_clearance: bool,
    spacing:             f32,
    form_spacing:        bool,
    align_items:         Alignment,
    justify_content:     Justification,
    background:          Option<Color>,
    wrap:                FlexWrap,
    self_hit:            bool,
    toolbar:             bool,
    toolbar_dividers:    Vec<RectF>,
    treatment:           Option<FlexTreatment>,
    band_paint_dirty:    bool,
    band_layout_dirty:   bool,
    band_size:           Size,
}

/// Convenience alias for [`Flex`], commonly constructed with [`Flex::row`].
///
/// This is the same type as `Flex`, not a distinct horizontal container. The
/// chosen constructor determines the axis, including when called via this alias.
pub type FlexRow = Flex;

/// Convenience alias for [`Flex`], commonly constructed with [`Flex::column`].
///
/// This is the same type as `Flex`, not a distinct vertical container. The
/// chosen constructor determines the axis, including when called via this alias.
pub type FlexColumn = Flex;

impl Flex {
    pub(crate) fn toolbar(axis: Axis, wrap: bool, spacing: f32) -> Self {
        let mut flex = if axis == Axis::Horizontal { Self::row() } else { Self::column() };
        flex.toolbar = true;
        flex.spacing = spacing;
        flex.align_items = Alignment::Center;
        if wrap {
            flex.wrap = FlexWrap::Wrap;
        }
        flex
    }

    /// Creates a horizontal, single-line container with no background.
    ///
    /// Padding and spacing start at zero; alignment and justification both
    /// start at their leading edge. Configure child growth on the tree's flex
    /// parameters rather than on this constructor.
    pub fn row() -> Self {
        Self {
            id:                  WidgetInternalId::new(),
            axis:                Axis::Horizontal,
            padding:             EdgeInsets::zero(),
            scrollbar_clearance: false,
            spacing:             0.0,
            form_spacing:        false,
            align_items:         Alignment::Start,
            justify_content:     Justification::Start,
            background:          None,
            wrap:                FlexWrap::NoWrap,
            self_hit:            true,
            toolbar:             false,
            toolbar_dividers:    Vec::new(),
            treatment:           None,
            band_paint_dirty:    false,
            band_layout_dirty:   false,
            band_size:           Size::zero(),
        }
    }

    /// Creates a vertical, single-line container with no background.
    ///
    /// Padding and spacing start at zero; alignment and justification both
    /// start at their leading edge. Configure child growth on the tree's flex
    /// parameters rather than on this constructor.
    pub fn column() -> Self {
        Self {
            id:                  WidgetInternalId::new(),
            axis:                Axis::Vertical,
            padding:             EdgeInsets::zero(),
            scrollbar_clearance: false,
            spacing:             0.0,
            form_spacing:        false,
            align_items:         Alignment::Start,
            justify_content:     Justification::Start,
            background:          None,
            wrap:                FlexWrap::NoWrap,
            self_hit:            true,
            toolbar:             false,
            toolbar_dividers:    Vec::new(),
            treatment:           None,
            band_paint_dirty:    false,
            band_layout_dirty:   false,
            band_size:           Size::zero(),
        }
    }

    /// Declines hits on this container without changing its children's eligibility.
    ///
    /// Use for passive layout content inside a Button so the Button remains the
    /// target over that content. Independently interactive children still receive
    /// their ordinary hits. Layout, clipping, focus and activation are unchanged.
    /// Rows and columns admit their own hits by default; message bands never do.
    pub fn without_self_hit(mut self) -> Self {
        self.self_hit = false;
        self
    }

    /// Sets the logical insets between the container edges and its contents.
    pub fn with_padding(mut self, padding: EdgeInsets) -> Self {
        self.padding = padding;
        self
    }

    /// Resolve symmetric horizontal content clearance for an ordinary
    /// action body under an overlay scrollbar at its current layout.
    pub(crate) fn with_scrollbar_content_clearance(mut self) -> Self {
        self.scrollbar_clearance = true;
        self
    }

    fn layout_padding(&self, cx: &LayoutContext) -> EdgeInsets {
        let mut padding = self.padding;
        if self.scrollbar_clearance {
            let scrollbar = cx.theme.scrollbar_geom;
            let clearance = scrollbar.thickness + scrollbar.hit_expansion;
            padding.left = clearance;
            padding.right = clearance;
        }
        padding
    }

    /// Sets the logical gap between adjacent children along the main axis.
    ///
    /// For one requested gap, use a [`FixedSpacer`](crate::widgets::fixed_spacer::FixedSpacer).
    /// For a share of free space, give a [`FlexSpacer`](crate::widgets::flex_spacer::FlexSpacer)
    /// a positive grow weight. A spacer is a child, so this spacing also applies beside it.
    pub fn with_spacing(mut self, spacing: f32) -> Self {
        self.set_spacing(spacing);
        self
    }

    pub(crate) fn with_form_spacing(mut self) -> Self {
        self.form_spacing = true;
        self
    }

    /// Replaces the stored logical gap between adjacent children.
    ///
    /// This assignment neither validates the value nor invalidates a mounted
    /// tree. The caller must arrange the appropriate layout invalidation.
    pub fn set_spacing(&mut self, spacing: f32) {
        self.spacing = spacing;
        self.form_spacing = false;
    }

    /// Returns the main-axis direction selected at construction.
    pub fn axis(&self) -> Axis {
        self.axis
    }

    /// Returns the currently stored logical gap between adjacent children.
    pub fn spacing(&self) -> f32 {
        self.spacing
    }

    /// Selects how children align on the cross axis within their line.
    pub fn with_align_items(mut self, align: Alignment) -> Self {
        self.align_items = align;
        self
    }

    /// Selects how remaining main-axis space is distributed within each line.
    pub fn with_justify_content(mut self, justify: Justification) -> Self {
        self.justify_content = justify;
        self
    }

    /// Adds a background fill behind the container's children.
    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Enables multiple lines when children exceed the available main-axis space.
    pub fn with_wrap(mut self) -> Self {
        self.wrap = FlexWrap::Wrap;
        self
    }

    /// Disables wrapping so children remain on a single line.
    pub fn without_wrap(mut self) -> Self {
        self.wrap = FlexWrap::NoWrap;
        self
    }
}

// Axis helper functions
fn main_size(size: Size, axis: Axis) -> f32 {
    match axis {
        Axis::Horizontal => size.width,
        Axis::Vertical => size.height,
    }
}

fn cross_size(size: Size, axis: Axis) -> f32 {
    match axis {
        Axis::Horizontal => size.height,
        Axis::Vertical => size.width,
    }
}

fn main_max(constraints: &Constraints, axis: Axis) -> f32 {
    match axis {
        Axis::Horizontal => constraints.max_width,
        Axis::Vertical => constraints.max_height,
    }
}

fn cross_max(constraints: &Constraints, axis: Axis) -> f32 {
    match axis {
        Axis::Horizontal => constraints.max_height,
        Axis::Vertical => constraints.max_width,
    }
}

fn cross_min(constraints: &Constraints, axis: Axis) -> f32 {
    match axis {
        Axis::Horizontal => constraints.min_height,
        Axis::Vertical => constraints.min_width,
    }
}

fn size_from_axes(main: f32, cross: f32, axis: Axis) -> Size {
    match axis {
        Axis::Horizontal => Size::new(main, cross),
        Axis::Vertical => Size::new(cross, main),
    }
}

fn definite_no_wrap_allocation(alignment: Alignment, flex: &crate::core::layout::FlexParams, main_max: f32, cross_max: f32) -> bool {
    alignment == Alignment::Stretch
        && cross_max.is_finite()
        && flex.basis.is_finite()
        && flex.basis > 0.0
        && (main_max.is_finite() || flex.grow == 0.0 && flex.shrink == 0.0)
}

fn no_wrap_justification(justification: Justification, count: usize, packed: f32, assigned_minimum: f32, spacing: f32) -> (f32, f32) {
    if count == 0 {
        return (0.0, spacing);
    }
    // A finite minimum is assigned space; a loose maximum is only a limit.
    let remaining = if assigned_minimum.is_finite() && packed.is_finite() {
        (assigned_minimum - packed).max(0.0)
    } else {
        0.0
    };
    match justification {
        Justification::Start => (0.0, spacing),
        Justification::Center => (remaining * 0.5, spacing),
        Justification::End => (remaining, spacing),
        Justification::SpaceBetween => (0.0, spacing + if count > 1 { remaining / (count - 1) as f32 } else { 0.0 }),
        Justification::SpaceAround => {
            let share = remaining / count as f32;
            (share * 0.5, spacing + share)
        }
        Justification::SpaceEvenly => {
            let share = remaining / (count + 1) as f32;
            (share, spacing + share)
        }
    }
}

/// Per-child flex item data
struct FlexItem {
    leading:       f32,
    divider:       bool,
    node:          NodeId,
    /// Main-axis size used for flex calculation (basis or measured)
    base_main:     f32,
    /// Natural main-axis measurement for natural-allocation comparisons.
    /// Unused when the child is guaranteed a final tight allocation.
    measured_main: f32,
    cross:         f32,
    final_main:    f32,
    grow:          f32,
    shrink:        f32,
}

// Layout helper implementations
impl Flex {
    fn layout_no_wrap(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        // Box model setup
        let margin = Margins::zero();
        let border = Borders::none();
        let padding = self.layout_padding(cx);

        let content_constraints = shrink_constraints(constraints, margin, border, padding);

        let main_max_space = main_max(&content_constraints, self.axis);
        let cross_max_space = cross_max(&content_constraints, self.axis);

        let mut items: Vec<FlexItem> = Vec::with_capacity(children.len());

        for &child_id in children {
            let flex = cx.tree.get_flex(child_id);

            if definite_no_wrap_allocation(self.align_items, &flex, main_max_space, cross_max_space) {
                // HAL-011 INV-FLEX-DEFINITE-ALLOCATION: these are distribution
                // inputs only. The existing final tight pass supplies the real
                // child allocation and logical content; no natural comparison
                // consumes measured_main for this guaranteed tight path.
                items.push(FlexItem {
                    leading:       0.0,
                    divider:       false,
                    node:          child_id,
                    base_main:     flex.basis,
                    measured_main: 0.0,
                    cross:         cross_max_space,
                    final_main:    flex.basis,
                    grow:          flex.grow,
                    shrink:        flex.shrink,
                });
                continue;
            }

            // INV-FLEX-MEASURE-UNBOUNDED uses natural main-axis measurements for distribution.
            // Bounding growable children here creates false overflow and can let shrink crush
            // fixed siblings, as in the Port/Timeout/Protocol row.
            //
            // SPEC-PM-005 §7 follows the child's viewport-constraint declaration.
            // When the parent itself offers no bound, a ScrollArea probe can return
            // a finite zero on that axis (SPEC-HAL-088 INV-SCROLL-FINITE-MEASURE).
            let needs_bounded_main = cx.tree.node(child_id).map(|n| n.widget.needs_viewport_constraint()).unwrap_or(false);
            let child_constraints = match self.axis {
                Axis::Horizontal => {
                    let main_max = if needs_bounded_main { content_constraints.max_width } else { f32::INFINITY };
                    Constraints::new(0.0, main_max, 0.0, content_constraints.max_height)
                }
                Axis::Vertical => {
                    let main_max = if needs_bounded_main { content_constraints.max_height } else { f32::INFINITY };
                    Constraints::new(0.0, content_constraints.max_width, 0.0, main_max)
                }
            };

            let measured_size = cx.layout_child(child_id, child_constraints);
            let measured_main = main_size(measured_size, self.axis);
            let measured_cross = cross_size(measured_size, self.axis);

            // Clamp infinity (safety net for nested layouts)
            let measured_main = if measured_main.is_infinite() { 0.0 } else { measured_main };
            let measured_cross = if measured_cross.is_infinite() { cross_max_space } else { measured_cross };

            // Invariant 4.1.1-2: Measurements must be valid (non-negative, non-NaN)
            debug_assert!(measured_main >= 0.0 && !measured_main.is_nan(), "Flex: child measured_main must be >= 0 and not NaN, got {}", measured_main);
            debug_assert!(measured_cross >= 0.0 && !measured_cross.is_nan(), "Flex: child measured_cross must be >= 0 and not NaN, got {}", measured_cross);

            let base_main = if flex.basis > 0.0 { flex.basis } else { measured_main };

            items.push(FlexItem {
                leading: 0.0,
                divider: false,
                node: child_id,
                base_main,
                measured_main,
                cross: measured_cross,
                final_main: base_main,
                grow: flex.grow,
                shrink: flex.shrink,
            });
        }

        // Calculate total spacing
        let total_spacing = if items.len() > 1 { self.spacing * (items.len() as f32 - 1.0) } else { 0.0 };

        // Calculate total base size
        let total_base: f32 = items.iter().map(|it| it.base_main).sum::<f32>() + total_spacing;

        // Distribute space
        if total_base <= main_max_space {
            // Free space - distribute to growing items
            let free = (main_max_space - total_base).max(0.0);
            let total_grow: f32 = items.iter().map(|it| it.grow).sum();

            // Guard: if free space is infinite (parent gave unbounded
            // constraints, e.g., ScrollArea), don't distribute.
            // Children stay at their base_main.
            if total_grow > 0.0 && free.is_finite() {
                for it in &mut items {
                    let share = free * (it.grow / total_grow);
                    it.final_main = it.base_main + share;
                }
            }
        } else {
            // Overflow - shrink items
            let deficit = total_base - main_max_space;
            let total_shrink_weight: f32 = items.iter().map(|it| it.base_main * it.shrink).sum();

            if total_shrink_weight > 0.0 {
                for it in &mut items {
                    let weight = it.base_main * it.shrink;
                    let shrink_amount = deficit * (weight / total_shrink_weight);
                    it.final_main = (it.base_main - shrink_amount).max(0.0);
                }
            }
        }

        // Calculate total final main size
        let total_final_main: f32 = items.iter().map(|it| it.final_main).sum::<f32>() + total_spacing;

        // Invariant 4.2.1-2: Distribution results must be valid
        for it in &items {
            debug_assert!(it.final_main >= 0.0, "Flex: final_main must be >= 0, got {}", it.final_main);
        }
        // Note: total_final_main may exceed main_max_space (content overflow).
        // This is valid in scroll contexts where ScrollArea passes bounded viewport
        // constraints (SPEC-HAL-086 Stage 8) and non-shrinkable children exceed
        // available space. Overflow is reported via LayoutResult.content_size;
        // returned size is clamped to constraints below.

        // Re-layout pass: give children tight main-axis constraints so their
        // internal layout uses the correct allocated size (CSS Flexbox behavior).
        // This fixes children that measured with loose constraints but now have
        // a different final size after grow/shrink distribution.
        for it in &mut items {
            let flex = cx.tree.get_flex(it.node);
            if definite_no_wrap_allocation(self.align_items, &flex, main_max_space, cross_max_space) {
                continue;
            }
            // Skip children whose size didn't change
            if (it.final_main - it.base_main).abs() < 0.5 {
                continue;
            }
            let tight = match self.axis {
                Axis::Horizontal => Constraints::new(it.final_main, it.final_main, 0.0, cross_max_space),
                Axis::Vertical => Constraints::new(0.0, cross_max_space, it.final_main, it.final_main),
            };
            let re_measured = cx.layout_child(it.node, tight);
            it.cross = cross_size(re_measured, self.axis);
        }

        // Cross axis sizing - respect min constraint for tight layouts
        let max_child_cross = items.iter().map(|it| it.cross).fold(0.0, f32::max);
        let cross_min_space = cross_min(&content_constraints, self.axis);
        let cross_size_final = if self.align_items == Alignment::Stretch && cross_max_space.is_finite() {
            cross_max_space
        } else {
            max_child_cross.max(cross_min_space).min(cross_max_space)
        };

        // Invariant 4.3.2: Cross size respects constraints
        debug_assert!(cross_size_final >= 0.0, "Flex: cross_size_final must be >= 0, got {}", cross_size_final);
        debug_assert!(
            cross_size_final >= cross_min_space - 0.1 && cross_size_final <= cross_max_space + 0.1,
            "Flex: cross_size_final ({}) must be within [{}, {}]",
            cross_size_final,
            cross_min_space,
            cross_max_space
        );

        let main_min_space = match self.axis {
            Axis::Horizontal => content_constraints.min_width,
            Axis::Vertical => content_constraints.min_height,
        };
        let (mut cursor, gap) = no_wrap_justification(self.justify_content, items.len(), total_final_main, main_min_space, self.spacing);

        // Compute content offset from box model
        let bm = compute_box_model(Size::zero(), margin, border, padding);
        let (content_offset_x, content_offset_y) = bm.content_offset;

        // Position each child
        for it in &items {
            // FIX #3: ScrollArea MUST NEVER have its cross-axis shrunk
            // If child is ScrollArea, force item_cross = cross_max_space
            let is_scroll_area = cx.tree.wants_scroll(it.node);

            // Cross axis alignment
            let item_cross = if is_scroll_area {
                // FIX #3: ScrollArea always gets full cross-axis space
                cross_max_space
            } else if self.align_items == Alignment::Stretch {
                cross_size_final
            } else {
                it.cross
            };

            let origin_cross = match self.align_items {
                Alignment::Start => 0.0,
                Alignment::End => (cross_size_final - item_cross).max(0.0),
                Alignment::Center => ((cross_size_final - item_cross) / 2.0).max(0.0),
                Alignment::Stretch => 0.0,
            };

            // Convert to (x, y, w, h) based on axis
            let rect = match self.axis {
                Axis::Horizontal => RectF::new(content_offset_x + cursor, content_offset_y + origin_cross, it.final_main, item_cross),
                Axis::Vertical => RectF::new(content_offset_x + origin_cross, content_offset_y + cursor, item_cross, it.final_main),
            };

            cx.set_child_rect(it.node, rect);
            cursor += it.final_main + gap;
        }

        // Use the existing allocation pass (SPEC-HAL-158 INV-TREE-4).
        let bounded_main = main_max_space.is_finite();
        let stretch_cross = self.align_items == Alignment::Stretch && cross_size_final.is_finite();
        for it in &items {
            let Some(rect) = cx.tree.get_rect(it.node) else {
                continue;
            };
            // SPEC-HAL-088 INV-SCROLL-FIXED-ALLOCATION delivers a finite fixed slot even on an unbounded axis.
            let tight_allocation = bounded_main || {
                let basis = cx.tree.get_flex(it.node).basis;
                basis.is_finite() && basis > 0.0 && it.grow == 0.0 && it.shrink == 0.0 && rect.width.is_finite() && rect.height.is_finite()
            };
            if tight_allocation {
                // SPEC-HAL-088 INV-SCROLL-TIGHT-CONSTRAINTS lets ScrollArea finalize its range here.
                // Matching dimensions alone cannot reuse a loose probe (SPEC-HAL-026).
                let size = cx.layout_child(it.node, Constraints::new(rect.width, rect.width, rect.height, rect.height));
                cx.set_child_rect(it.node, RectF::new(rect.x, rect.y, size.width, size.height));
                continue;
            }

            // Stretch can deliver a finite cross allocation while keeping the main axis natural.
            // A zero fill measurement remains provisional (SPEC-PM-005 R1 and R3).
            if !stretch_cross {
                continue;
            }
            let allocated_cross = match self.axis {
                Axis::Horizontal => rect.height,
                Axis::Vertical => rect.width,
            };
            let basis_neutral = (it.base_main - it.measured_main).abs() < 0.5;
            let main_unchanged = (it.final_main - it.measured_main).abs() < 0.5;
            let cross_unchanged = (allocated_cross - it.cross).abs() < 0.5;
            let needs_viewport = cx.tree.node(it.node).map(|n| n.widget.needs_viewport_constraint()).unwrap_or(false);
            if basis_neutral && main_unchanged && cross_unchanged && !needs_viewport {
                continue;
            }
            if cross_unchanged {
                continue;
            }
            let constraints = match self.axis {
                Axis::Horizontal => Constraints::new(0.0, f32::INFINITY, rect.height, rect.height),
                Axis::Vertical => Constraints::new(rect.width, rect.width, 0.0, f32::INFINITY),
            };
            cx.relayout_child_with_constraints(it.node, constraints);
        }

        // INV-FLEX-NOWRAP-REPOSITION: Reposition children after second pass.
        // Child heights/widths may have changed during relayout (e.g., FlowGrid rewrap).
        // Recompute positions using actual rect sizes, not measured values.
        let actual_packed_main = items
            .iter()
            .filter_map(|it| cx.tree.get_rect(it.node))
            .map(|rect| main_size(Size::new(rect.width, rect.height), self.axis))
            .sum::<f32>()
            + total_spacing;
        let (leading, final_gap) = no_wrap_justification(self.justify_content, items.len(), actual_packed_main, main_min_space, self.spacing);
        let mut reposition_cursor = leading;
        for it in &items {
            if let Some(old_rect) = cx.tree.get_rect(it.node) {
                // Get actual main-axis size from the rect (updated by relayout)
                let actual_main = main_size(Size::new(old_rect.width, old_rect.height), self.axis);

                // Recompute cross-axis alignment with actual cross size
                let actual_cross = cross_size(Size::new(old_rect.width, old_rect.height), self.axis);
                let is_scroll_area = cx.tree.wants_scroll(it.node);

                let item_cross = if is_scroll_area {
                    cross_max_space
                } else if self.align_items == Alignment::Stretch {
                    cross_size_final
                } else {
                    actual_cross
                };

                let origin_cross = match self.align_items {
                    Alignment::Start => 0.0,
                    Alignment::End => (cross_size_final - item_cross).max(0.0),
                    Alignment::Center => ((cross_size_final - item_cross) / 2.0).max(0.0),
                    Alignment::Stretch => 0.0,
                };

                // Build new rect with updated position, preserving size from relayout
                let new_rect = match self.axis {
                    Axis::Horizontal => RectF::new(content_offset_x + reposition_cursor, content_offset_y + origin_cross, old_rect.width, item_cross),
                    Axis::Vertical => RectF::new(content_offset_x + origin_cross, content_offset_y + reposition_cursor, item_cross, old_rect.height),
                };

                cx.set_child_rect(it.node, new_rect);
                reposition_cursor += actual_main + final_gap;
            }
        }

        // INV-FLEX-NOWRAP-SHRINKWRAP: Return intrinsic content size, not constraint.
        // Flex must shrink-wrap to content unless children have grow > 0.
        // max_height/max_width is an upper bound, not a sizing directive.
        //
        // Intrinsic size excludes justification shares; logical overflow below
        // still includes the actual positions after tight delivery.
        let actual_content_main = actual_packed_main;
        let positioned_main = if !items.is_empty() { reposition_cursor - final_gap } else { 0.0 };

        let content = size_from_axes(actual_content_main, cross_size_final, self.axis);

        // Add box model back
        let bm = compute_box_model(content, margin, border, padding);

        // Constrained size (clamped to constraints) - what we render as
        let constrained_size = constraints.constrain(bm.size);

        // Aggregate the child extents for the enclosing scroll range.
        let mut total_content_main = leading;
        let mut max_content_cross = 0.0f32;
        for (idx, it) in items.iter().enumerate() {
            // SPEC-HAL-088 INV-SCROLL-NESTED-EXTENT counts only the allocated rect for a child scrollport.
            let extent = if cx.tree.node(it.node).is_some_and(|node| node.layout_scroll_offset.is_some()) {
                cx.tree.get_rect(it.node).map(|rect| Size::new(rect.width, rect.height))
            } else {
                cx.tree.get_content_size(it.node)
            };
            if let Some(extent) = extent {
                let child_main = main_size(extent, self.axis);
                let child_cross = cross_size(extent, self.axis);
                total_content_main += child_main;
                max_content_cross = max_content_cross.max(child_cross);
                if idx + 1 < items.len() {
                    total_content_main += final_gap;
                }
            }
        }
        // SPEC-PM-005 R2 retains the bases and spacing before shrink as a floor.
        // The enclosing scroll owner needs the logical extent even when children compress.
        let full_content_main = total_content_main.max(positioned_main).max(actual_content_main).max(total_base);
        let full_content_cross = max_content_cross.max(cross_size_final);
        let full_content = size_from_axes(full_content_main, full_content_cross, self.axis);
        let full_bm = compute_box_model(full_content, margin, border, padding);
        let full_content_size = full_bm.size;

        LayoutResult::new(constrained_size, full_content_size)
    }

    fn layout_wrap(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        self.toolbar_dividers.clear();
        // HAL_PROFILE_RESIZE: Count layout_wrap calls
        crate::core::app::profiler_inc_layout_wrap_call();

        // Same box model setup as in layout_no_wrap
        let margin = Margins::zero();
        let border = Borders::none();
        let padding = self.layout_padding(cx);

        let content_constraints = shrink_constraints(constraints, margin, border, padding);

        let main_max_space = main_max(&content_constraints, self.axis);
        let cross_max_space = cross_max(&content_constraints, self.axis);

        // ---------- 1) MEASURE ALL CHILDREN ----------
        // Use loose constraints so children report their natural size
        // (needed for flex distribution and alignment to work properly)
        let measure_constraints = Constraints::new(0.0, content_constraints.max_width, 0.0, content_constraints.max_height);
        let mut measured_items: Vec<FlexItem> = Vec::with_capacity(children.len());

        for &child_id in children {
            let flex = cx.tree.get_flex(child_id);
            let measured_size = if self.toolbar {
                let bounded = cx.tree.needs_viewport_constraint(child_id);
                let mut offer = measure_constraints;
                if !bounded {
                    offer = Constraints::unbounded();
                }
                if flex.basis > 0.0 {
                    match self.axis {
                        Axis::Horizontal => {
                            offer.min_width = flex.basis;
                            offer.max_width = flex.basis;
                        }
                        Axis::Vertical => {
                            offer.min_height = flex.basis;
                            offer.max_height = flex.basis;
                        }
                    }
                }
                assert!(
                    !bounded || (offer.max_width.is_finite() && offer.max_height.is_finite()),
                    "HAL405: viewport-dependent toolbar children require an explicitly bounded slot"
                );
                let result = cx.layout_child_full(child_id, offer);
                Size::new(result.size.width.max(result.content_size.width), result.size.height.max(result.content_size.height))
            } else {
                cx.layout_child(child_id, measure_constraints)
            };

            let measured_main = main_size(measured_size, self.axis);
            let measured_cross = cross_size(measured_size, self.axis);

            // Invariant 4.1.1-2: Measurements must be valid (non-negative, non-NaN)
            debug_assert!(measured_main >= 0.0 && !measured_main.is_nan(), "Flex wrap: child measured_main must be >= 0 and not NaN, got {}", measured_main);
            debug_assert!(
                measured_cross >= 0.0 && !measured_cross.is_nan(),
                "Flex wrap: child measured_cross must be >= 0 and not NaN, got {}",
                measured_cross
            );

            let base_main = if flex.basis > 0.0 { flex.basis } else { measured_main };

            assert!(
                !self.toolbar || (measured_main.is_finite() && measured_cross.is_finite() && measured_main >= 0.0 && measured_cross >= 0.0),
                "HAL405: toolbar children must report finite nonnegative natural extents"
            );
            measured_items.push(FlexItem {
                leading: 0.0,
                divider: self.toolbar
                    && cx
                        .tree
                        .node(child_id)
                        .and_then(|node| node.widget.as_any().downcast_ref::<crate::widgets::toolbar::ToolbarGroup>())
                        .is_some_and(|group| group.has_divider()),
                node: child_id,
                base_main,
                measured_main,
                cross: measured_cross,
                final_main: base_main,
                grow: flex.grow,
                shrink: if self.toolbar { 0.0 } else { flex.shrink },
            });
        }

        // Early-out: no children
        if measured_items.is_empty() {
            let bm = compute_box_model(Size::zero(), margin, border, padding);
            return LayoutResult::fit(constraints.constrain(bm.size));
        }

        // ---------- 2) GROUP INTO LINES ----------
        struct FlexLine {
            items:         Vec<FlexItem>,
            base_main_sum: f32,
            cross_max:     f32,
        }

        let mut lines: Vec<FlexLine> = Vec::new();
        let mut current = FlexLine {
            items:         Vec::new(),
            base_main_sum: 0.0,
            cross_max:     0.0,
        };

        for mut item in measured_items.into_iter() {
            if self.toolbar && item.base_main == 0.0 && item.cross == 0.0 && item.grow == 0.0 {
                cx.set_child_rect(item.node, RectF::zero());
                continue;
            }
            item.leading = if self.toolbar {
                if current.base_main_sum == 0.0 { 0.0 } else { self.spacing }
            } else if current.items.is_empty() {
                0.0
            } else {
                self.spacing
            };
            if self.toolbar && item.divider && item.leading > 0.0 {
                item.leading += cx.theme.geometry.divider.thickness;
            }
            if self.toolbar && item.base_main == 0.0 && item.cross == 0.0 {
                item.leading = 0.0;
            }
            let item_main = item.base_main;
            let item_cross = item.cross;

            // main size if we add this item to current line
            let predicted = if current.items.is_empty() { item_main } else { current.base_main_sum + item.leading + item_main };
            assert!(!self.toolbar || predicted.is_finite(), "HAL405: toolbar main extent overflow");

            let should_wrap = (!self.toolbar || self.wrap == FlexWrap::Wrap)
                && (if self.toolbar { current.base_main_sum > 0.0 } else { !current.items.is_empty() })
                && main_max_space.is_finite()
                && predicted > main_max_space;

            if should_wrap {
                if self.toolbar {
                    while current.items.last().is_some_and(|item| item.base_main == 0.0 && item.cross == 0.0) {
                        let empty = current.items.pop().unwrap();
                        cx.set_child_rect(empty.node, RectF::zero());
                    }
                }
                item.leading = 0.0;
                // close current line
                lines.push(current);
                current = FlexLine {
                    items:         Vec::new(),
                    base_main_sum: 0.0,
                    cross_max:     0.0,
                };
            }

            if !current.items.is_empty() {
                current.base_main_sum += item.leading;
            }
            current.base_main_sum += item_main;
            current.cross_max = current.cross_max.max(item_cross);
            current.items.push(item);
        }

        if self.toolbar && current.base_main_sum == 0.0 && current.cross_max == 0.0 {
            for item in &current.items {
                cx.set_child_rect(item.node, RectF::zero());
            }
        } else if !current.items.is_empty() {
            lines.push(current);
        }

        // ---------- 3) FLEX DISTRIBUTION PER LINE ----------
        fn distribute_line(line: &mut FlexLine, main_limit: f32, spacing: f32, toolbar: bool) -> f32 {
            let count = line.items.len();
            if count == 0 {
                return 0.0;
            }

            let total_spacing = if toolbar {
                line.items.iter().map(|item| item.leading).sum()
            } else if count > 1 {
                spacing * (count as f32 - 1.0)
            } else {
                0.0
            };

            let base_sum: f32 = line.items.iter().map(|it| it.base_main).sum::<f32>();
            let total_base = base_sum + total_spacing;

            if !main_limit.is_finite() {
                // unbounded main axis: keep base sizes
                for it in &mut line.items {
                    it.final_main = it.base_main;
                }
                return total_base;
            }

            if total_base <= main_limit {
                // GROW
                let free = (main_limit - total_base).max(0.0);
                let total_grow: f32 = line.items.iter().map(|it| it.grow).sum();

                if total_grow > 0.0 {
                    for it in &mut line.items {
                        let share = free * (it.grow / total_grow);
                        it.final_main = it.base_main + share;
                    }
                } else {
                    for it in &mut line.items {
                        it.final_main = it.base_main;
                    }
                }
            } else {
                // SHRINK
                let deficit = total_base - main_limit;
                let total_shrink_weight: f32 = line.items.iter().map(|it| it.base_main * it.shrink).sum();

                if total_shrink_weight > 0.0 {
                    for it in &mut line.items {
                        let weight = it.base_main * it.shrink;
                        let shrink_amount = deficit * (weight / total_shrink_weight);
                        it.final_main = (it.base_main - shrink_amount).max(0.0);
                    }
                } else {
                    for it in &mut line.items {
                        it.final_main = it.base_main;
                    }
                }
            }

            // Invariant 4.2.1: Distribution results must be valid
            for it in &line.items {
                debug_assert!(it.final_main >= 0.0, "Flex wrap: final_main must be >= 0, got {}", it.final_main);
            }

            // return final total main for this line
            line.items.iter().map(|it| it.final_main).sum::<f32>() + total_spacing
        }

        let num_lines = lines.len();
        let mut line_final_mains: Vec<f32> = Vec::with_capacity(num_lines);

        for line in lines.iter_mut() {
            let line_main = distribute_line(line, main_max_space, self.spacing, self.toolbar);
            line_final_mains.push(line_main);
        }

        // Note: cross_size_final will be computed after second pass with updated heights

        // ---------- 4) POSITION CHILDREN ----------
        let bm = compute_box_model(Size::zero(), margin, border, padding);
        let (content_offset_x, content_offset_y) = bm.content_offset;

        let mut cross_cursor = 0.0;

        for (line_index, line) in lines.iter().enumerate() {
            let line_main_total = line_final_mains[line_index];
            let line_cross = line.cross_max;

            let space_left = if main_max_space.is_finite() { (main_max_space - line_main_total).max(0.0) } else { 0.0 };

            let (mut main_cursor, gap) = match self.justify_content {
                Justification::Start => (0.0, self.spacing),
                Justification::End => (space_left, self.spacing),
                Justification::Center => (space_left / 2.0, self.spacing),
                Justification::SpaceBetween => {
                    let gap = if line.items.len() > 1 { space_left / (line.items.len() as f32 - 1.0) } else { 0.0 };
                    (0.0, gap)
                }
                Justification::SpaceAround => {
                    let gap = if !line.items.is_empty() { space_left / line.items.len() as f32 } else { 0.0 };
                    (gap / 2.0, gap)
                }
                Justification::SpaceEvenly => {
                    let gap = if !line.items.is_empty() { space_left / (line.items.len() as f32 + 1.0) } else { 0.0 };
                    (gap, gap)
                }
            };

            for (idx, it) in line.items.iter().enumerate() {
                if self.toolbar {
                    main_cursor += it.leading;
                }
                // FIX #3: ScrollArea MUST NEVER have its cross-axis shrunk
                let is_scroll_area = !self.toolbar && cx.tree.wants_scroll(it.node);

                let item_cross = if is_scroll_area {
                    // FIX #3: ScrollArea always gets full cross-axis space
                    cross_max_space
                } else if self.align_items == Alignment::Stretch {
                    line_cross
                } else {
                    it.cross
                };

                let origin_cross = match self.align_items {
                    Alignment::Start => 0.0,
                    Alignment::End => (line_cross - item_cross).max(0.0),
                    Alignment::Center => ((line_cross - item_cross) / 2.0).max(0.0),
                    Alignment::Stretch => 0.0,
                };

                let rect = match self.axis {
                    Axis::Horizontal => RectF::new(content_offset_x + main_cursor, content_offset_y + cross_cursor + origin_cross, it.final_main, item_cross),
                    Axis::Vertical => RectF::new(content_offset_x + cross_cursor + origin_cross, content_offset_y + main_cursor, item_cross, it.final_main),
                };

                cx.set_child_rect(it.node, rect);

                main_cursor += it.final_main;
                if !self.toolbar && idx + 1 < line.items.len() {
                    main_cursor += gap;
                }
            }

            cross_cursor += line_cross;
            if line_index + 1 < lines.len() {
                cross_cursor += self.spacing;
            }
        }

        // Second layout pass: re-layout children with tight width, loose height.
        // This allows children with fixed height (e.g., Container.with_height(50)) to compute their own height.
        //
        // OPTIMIZATION: Skip relayout when we can prove the result would be identical.
        //
        // Pass 1 constraints: (0, max_width, 0, max_height) - loose
        // Pass 2 constraints: (rect.width, rect.width, 0, INFINITY) - tight width, unbounded height
        //
        // Skip condition: Width unchanged AND height unconstrained (provably safe):
        //   measured_main == final_main AND cross_max_space was INFINITY
        //   → Both passes have identical effective constraints
        //
        // NOTE: We do NOT skip based on height_stable() because that only guarantees
        // the node's own height won't change - children still need constraint propagation.
        let cross_unconstrained = cross_max_space.is_infinite();

        for line in &lines {
            for it in &line.items {
                let width_unchanged = (it.measured_main - it.final_main).abs() < 0.001;

                // Only safe to skip when width is truly unchanged AND cross is unconstrained.
                // height_stable() only guarantees the node's own height won't change - it does
                // NOT mean children are width-insensitive. Children must receive new constraints
                // when width changes, even if parent height is stable.
                if cross_unconstrained && width_unchanged {
                    continue;
                }

                // Width changed: must relayout to propagate constraints to children
                if let Some(rect) = cx.tree.get_rect(it.node) {
                    let constraints = if self.toolbar {
                        Constraints::tight(Size::new(rect.width, rect.height))
                    } else {
                        Constraints::new(rect.width, rect.width, 0.0, f32::INFINITY)
                    };
                    cx.relayout_child_with_constraints(it.node, constraints);
                }
            }
        }

        // ---------- 4.5) UPDATE LINE HEIGHTS AFTER SECOND PASS ----------
        // Children may have changed height after relayout, so recompute line cross_max
        // and update child positions accordingly
        let mut updated_cross_total = 0.0;
        let mut line_cross_heights: Vec<f32> = Vec::with_capacity(lines.len());

        for line in &lines {
            let mut line_cross_max = 0.0f32;
            for it in &line.items {
                if let Some(rect) = cx.tree.get_rect(it.node) {
                    let child_cross = cross_size(Size::new(rect.width, rect.height), self.axis);
                    line_cross_max = line_cross_max.max(child_cross);
                }
            }
            line_cross_heights.push(line_cross_max);
            updated_cross_total += line_cross_max;
        }

        // Add spacing between lines
        if lines.len() > 1 {
            updated_cross_total += self.spacing * (lines.len() as f32 - 1.0);
        }

        // INV-FLEX-CONTAINMENT: Cross size must contain all children.
        // Don't clamp below child extent, but respect min constraint.
        let cross_min_space = cross_min(&content_constraints, self.axis);
        let cross_size_final = updated_cross_total.max(cross_min_space);

        // Re-position children with updated line heights
        let mut cross_cursor = 0.0;
        let mut overflow_main = 0.0_f32;
        let mut overflow_cross = 0.0_f32;
        for (line_index, line) in lines.iter().enumerate() {
            let line_cross = line_cross_heights[line_index];
            let line_main_total = line_final_mains[line_index];

            let space_left = if main_max_space.is_finite() { (main_max_space - line_main_total).max(0.0) } else { 0.0 };

            let (mut main_cursor, gap) = match self.justify_content {
                Justification::Start => (0.0, self.spacing),
                Justification::End => (space_left, self.spacing),
                Justification::Center => (space_left / 2.0, self.spacing),
                Justification::SpaceBetween => {
                    let gap = if line.items.len() > 1 { space_left / (line.items.len() as f32 - 1.0) } else { 0.0 };
                    (0.0, gap)
                }
                Justification::SpaceAround => {
                    let gap = if !line.items.is_empty() { space_left / line.items.len() as f32 } else { 0.0 };
                    (gap / 2.0, gap)
                }
                Justification::SpaceEvenly => {
                    let gap = if !line.items.is_empty() { space_left / (line.items.len() as f32 + 1.0) } else { 0.0 };
                    (gap, gap)
                }
            };

            for (idx, it) in line.items.iter().enumerate() {
                if self.toolbar {
                    main_cursor += it.leading;
                }
                if let Some(old_rect) = cx.tree.get_rect(it.node) {
                    // FIX #3: ScrollArea MUST NEVER have its cross-axis shrunk
                    let is_scroll_area = !self.toolbar && cx.tree.wants_scroll(it.node);

                    let item_cross = if is_scroll_area {
                        // FIX #3: ScrollArea always gets full cross-axis space
                        cross_max_space
                    } else if self.align_items == Alignment::Stretch {
                        line_cross
                    } else {
                        cross_size(Size::new(old_rect.width, old_rect.height), self.axis)
                    };

                    let origin_cross = match self.align_items {
                        Alignment::Start => 0.0,
                        Alignment::End => (line_cross - item_cross).max(0.0),
                        Alignment::Center => ((line_cross - item_cross) / 2.0).max(0.0),
                        Alignment::Stretch => 0.0,
                    };

                    let rect = match self.axis {
                        Axis::Horizontal => {
                            RectF::new(content_offset_x + main_cursor, content_offset_y + cross_cursor + origin_cross, old_rect.width, item_cross)
                        }
                        Axis::Vertical => {
                            RectF::new(content_offset_x + cross_cursor + origin_cross, content_offset_y + main_cursor, item_cross, old_rect.height)
                        }
                    };

                    cx.set_child_rect(it.node, rect);
                    if self.toolbar {
                        if let Some(extent) = cx.tree.get_content_size(it.node) {
                            overflow_main = overflow_main.max(main_cursor + main_size(extent, self.axis));
                            overflow_cross = overflow_cross.max(cross_cursor + origin_cross + cross_size(extent, self.axis));
                        }
                    }
                    if self.toolbar && it.divider && it.leading > 0.0 {
                        let thickness = cx.theme.geometry.divider.thickness;
                        let center = main_cursor - it.leading * 0.5 - thickness * 0.5;
                        let cross_inset = if cx.theme.measured_desktop() { 4.0 } else { cx.theme.spacing.s };
                        let inset = cross_inset.min(line_cross * 0.5);
                        self.toolbar_dividers.push(match self.axis {
                            Axis::Horizontal => {
                                RectF::new(content_offset_x + center, content_offset_y + cross_cursor + inset, thickness, (line_cross - 2.0 * inset).max(0.0))
                            }
                            Axis::Vertical => {
                                RectF::new(content_offset_x + cross_cursor + inset, content_offset_y + center, (line_cross - 2.0 * inset).max(0.0), thickness)
                            }
                        });
                    }

                    main_cursor += match self.axis {
                        Axis::Horizontal => old_rect.width,
                        Axis::Vertical => old_rect.height,
                    };
                    if !self.toolbar && idx + 1 < line.items.len() {
                        main_cursor += gap;
                    }
                }
            }

            cross_cursor += line_cross;
            if line_index + 1 < lines.len() {
                cross_cursor += self.spacing;
            }
        }

        // ---------- 5) FINAL CONTAINER SIZE ----------
        let final_main = if main_max_space.is_finite() {
            main_max_space
        } else {
            line_final_mains.iter().copied().fold(0.0, f32::max) // widest line
        };

        // INV-FLEX-CONTAINMENT: Size must fully contain all children.
        // Don't clamp cross axis below child extent even if it exceeds constraints.
        let content = size_from_axes(final_main, cross_size_final, self.axis);
        let bm = compute_box_model(content, margin, border, padding);
        let constrained_size = if self.toolbar { constraints.constrain(bm.size) } else { bm.size };

        // Full content size uses unclamped cross dimension
        let required_main = line_final_mains.iter().copied().fold(0.0, f32::max).max(overflow_main);
        let full_content =
            size_from_axes(if self.toolbar { final_main.max(required_main) } else { final_main }, updated_cross_total.max(overflow_cross), self.axis);
        let full_bm = compute_box_model(full_content, margin, border, padding);
        let full_content_size = full_bm.size;

        assert!(!self.toolbar || (full_content_size.width.is_finite() && full_content_size.height.is_finite()), "HAL405: composed toolbar extent overflow");

        LayoutResult::new(constrained_size, full_content_size)
    }
}

impl WidgetDowncast for Flex {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Flex {
    fn hit_testable(&self) -> bool {
        self.self_hit && self.message_band().is_none()
    }

    fn update(&mut self, _: f32, cx: &mut crate::core::widget::UpdateContext) {
        if std::mem::take(&mut self.band_layout_dirty) {
            cx.invalidate_layout();
        }
        if std::mem::take(&mut self.band_paint_dirty) {
            cx.invalidate_paint();
        }
    }

    fn clip_bounds(&self) -> Option<RectF> {
        self.message_band().map(|_| RectF::new(0.0, 0.0, self.band_size.width, self.band_size.height))
    }

    fn theme_change_requires_layout(&self, previous: &crate::core::theme::Theme, next: &crate::core::theme::Theme) -> bool {
        (self.scrollbar_clearance
            && previous.scrollbar_geom.thickness + previous.scrollbar_geom.hit_expansion != next.scrollbar_geom.thickness + next.scrollbar_geom.hit_expansion)
            || (self.form_spacing && previous.measured_desktop() != next.measured_desktop())
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        if self.form_spacing {
            self.spacing = if cx.theme.measured_desktop() { 4.0 } else { 0.0 };
        }
        let result = if self.toolbar {
            self.layout_wrap(cx, constraints, children)
        } else {
            match self.wrap {
                FlexWrap::NoWrap => {
                    // Non-wrapped: returns LayoutResult with proper content_size for scroll
                    self.layout_no_wrap(cx, constraints, children)
                }
                FlexWrap::Wrap => {
                    // Wrapped: may overflow, returns LayoutResult with proper content_size
                    self.layout_wrap(cx, constraints, children)
                }
            }
        };
        self.band_size = result.size;
        self.band_layout_dirty = false;
        result
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        for band in &self.toolbar_dividers {
            crate::widgets::divider::paint_divider(cx, RectF::new(rect.x + band.x, rect.y + band.y, band.width, band.height), cx.theme.colors.borders.default);
        }
        // Paint background if set
        match self.treatment {
            Some(FlexTreatment::Message(style)) => self.paint_message_band(cx, rect, style),
            Some(FlexTreatment::Surface(style)) => self.paint_surface(cx, rect, style),
            None => {
                if let Some(color) = self.background {
                    cx.scene.push_rect(rect, color, 0, cx.scene_key);
                }
            }
        }
        // Children are painted by traversal
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "Flex"
    }

    fn layout_axis(&self) -> Option<crate::core::layout::Axis> {
        Some(self.axis)
    }
}

#[cfg(test)]
mod visual_tests {
    use super::*;
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            composition::{mount, toolbar_group, widget},
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::{
            fixed_spacer::FixedSpacer,
            toolbar::{ToolbarGroup, ToolbarGroupBoundary},
        },
    };

    #[test]
    fn records_visual_toolbar_separator_uses_actual_padded_group_gap() {
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Flex::toolbar(axis, false, 8.0).with_padding(EdgeInsets {
                    left:   13.0,
                    right:  7.0,
                    top:    11.0,
                    bottom: 5.0,
                })),
                None,
                0,
            );
            let (a, _) = mount(&mut tree, root, toolbar_group(ToolbarGroup::with_axis(axis), (widget(FixedSpacer::new(72.0, 28.0)),)).capture()).unwrap();
            let (b, _) = mount(
                &mut tree,
                root,
                toolbar_group(ToolbarGroup::with_axis(axis).with_boundary(ToolbarGroupBoundary::Divider), (widget(FixedSpacer::new(72.0, 28.0)),)).capture(),
            )
            .unwrap();
            let mut frames = RetainedSceneTestHarness::new();
            let mut text = FontManagerTextEngine::new();
            let theme = Theme::light();
            frames.frame(&mut tree, root, Constraints::tight(Size::new(280.0, 180.0)), &theme, &mut text, &crate::core::icons::builtin_registry());
            let a = tree.get_rect(tree.resolve_widget(&a).unwrap()).unwrap();
            let b = tree.get_rect(tree.resolve_widget(&b).unwrap()).unwrap();
            let flex = tree.node(root).unwrap().widget.as_any().downcast_ref::<Flex>().unwrap();
            assert_eq!(flex.toolbar_dividers.len(), 1);
            let stroke = flex.toolbar_dividers[0];
            let (start, end, stroke_start, stroke_end, cross_start, cross_end) = match axis {
                Axis::Horizontal => (a.right(), b.x, stroke.x, stroke.right(), stroke.y, stroke.bottom()),
                Axis::Vertical => (a.bottom(), b.y, stroke.y, stroke.bottom(), stroke.x, stroke.right()),
            };
            assert!(stroke_start > start && stroke_end < end, "stroke {stroke:?} stays in the real gap between {a:?} and {b:?}");
            assert!(((stroke_start + stroke_end) - (start + end)).abs() < 0.001);
            let (low, high) = match axis {
                Axis::Horizontal => (b.y, b.bottom()),
                Axis::Vertical => (b.x, b.right()),
            };
            assert!(cross_start >= low && cross_end <= high, "cross-axis offsets use the same content allocation");
        }
    }
}
