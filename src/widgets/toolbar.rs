//! HAL405 retained toolbar infrastructure and ordinary structural groups.
//!
//! The band mounts one ScrollArea and private strip; real controls remain
//! ordinary children with their existing editing, activation and input owners.
//! Direct mounting and HAL419 checked recipes share the same assembly. These
//! APIs add no command registry, focus/selection scope or separate widget list.

use super::{flex::Flex, scroll_area::ScrollArea};
use crate::{
    core::{
        deferred_wiring::{Deferred, DeferredWiring},
        layout::{Alignment, Axis, Borders, Constraints, EdgeInsets, LayoutResult, Margins, shrink_constraints},
        math::{RectF, Size, snap_to_physical},
        paint::Color,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetTree},
    },
    utils::id::WidgetInternalId,
};

#[cfg(test)]
mod tests;

/// Main-axis packing policy using the existing scroll and layout owners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarOverflow {
    /// Default ordered single line, with ordinary scrolling for actual overflow.
    #[default]
    Scroll,

    /// Pack complete existing units in order, retaining the same ScrollArea for
    /// true overflow. This does not turn controls into menu items or hide them.
    Wrap,
}

/// Boundary edge of the actual toolbar allocation, independent of band fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarEdge {
    /// Top boundary.
    Top,

    /// Right boundary; the implicit default for a vertical toolbar.
    Right,

    /// Bottom boundary; the implicit default for a horizontal toolbar.
    Bottom,

    /// Left boundary.
    Left,
}

/// Band-only fill treatment, without restyling the contained controls.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ToolbarAppearance {
    /// Resolve the existing theme toolbar-band gradient; the default treatment.
    #[default]
    Default,

    /// Emit no band background. The separately selected boundary edge remains.
    Transparent,

    /// Fill the band with the supplied raw `Color` payload, without validation.
    Solid(Color),
}

/// Leading boundary request projected by the actual parent strip/Flex.
///
/// This is structural layout data, not an active boundary or business scope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarGroupBoundary {
    /// Default: no divider; ordinary inter-unit spacing still applies.
    #[default]
    None,

    /// Use the same ordinary inter-unit spacing, without extra divider thickness
    /// or an additional gap beyond that spacing.
    Gap,

    /// Request a leading divider under the parent's existing line/adjacency
    /// rules. The group does not paint a second independent leading divider.
    Divider,
}

/// Copyable receipt of actual structural nodes created by [`Toolbar::mount`].
///
/// These raw IDs belong to the owning WidgetTree and its real mount lifetime;
/// copying this receipt grants neither typed-handle lifetime authority nor an
/// independently owned widget list. Add ordinary groups/controls under `content`.
#[derive(Clone, Copy, Debug)]
pub struct MountedToolbar {
    /// Outer retained band node.
    pub toolbar: NodeId,

    /// Actual ScrollArea owning the viewport, range and scroll interaction.
    pub scroll: NodeId,

    /// Actual private strip node, the parent for ordinary groups/direct controls.
    pub content: NodeId,
}

/// Noninteractive retained band and fixed Toolbar → ScrollArea → strip assembly.
///
/// Ordinary direct children or [`ToolbarGroup`] nodes contain the real controls,
/// which keep their own editing, activation, availability, focus, capture and
/// overlay behavior. Grouping adds no action system or exclusive selection.
/// Construction builders configure this owner; they do not independently
/// schedule layout or frames. `Default` creates the same fresh state as `new`.
pub struct Toolbar {
    /// Fresh retained identity, preserved by consuming configuration builders.
    id: WidgetInternalId,

    /// Required actual scroll role, wired once during infrastructure assembly.
    scroll: Deferred<NodeId>,

    /// Existing engine-owned DeferredWiring seal state.
    sealed: bool,

    /// Constructor-authored main axis for the strip and scroll fit sizing.
    axis: Axis,

    /// Constructor-authored cross alignment delegated to the real strip Flex.
    cross_alignment: Alignment,

    /// Packing policy; both cases retain the same actual scroll owner.
    overflow: ToolbarOverflow,

    /// Raw override; absence resolves the current theme's m/s padding in Layout.
    padding: Option<EdgeInsets>,

    /// Optional between-unit spacing; absence resolves theme.spacing.m in Layout.
    group_spacing: Option<f32>,

    /// Band fill only; real controls retain their own materials.
    appearance: ToolbarAppearance,

    /// Unset chooses the axis default; Some(None) explicitly suppresses the edge.
    edge: Option<Option<ToolbarEdge>>,
}

impl Default for Toolbar {
    fn default() -> Self {
        Self::new()
    }
}

impl Toolbar {
    /// Allocate fresh identity and unset/unsealed required scroll wiring, with
    /// Horizontal axis, Center cross alignment, Scroll packing, theme-derived
    /// padding/group spacing, default band fill and implicit attached edge.
    pub fn new() -> Self {
        Self {
            id:              WidgetInternalId::new(),
            scroll:          Deferred::new(),
            sealed:          false,
            axis:            Axis::Horizontal,
            cross_alignment: Alignment::Center,
            overflow:        ToolbarOverflow::Scroll,
            padding:         None,
            group_spacing:   None,
            appearance:      ToolbarAppearance::Default,
            edge:            None,
        }
    }

    /// Store the construction axis, preserving identity. The implicit boundary
    /// is Bottom for Horizontal or Right for Vertical unless explicitly set.
    pub fn with_axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Store the ordinary strip's construction-time cross alignment; default is
    /// Center. Child allocation remains with the existing layout owners.
    pub fn with_cross_alignment(mut self, alignment: Alignment) -> Self {
        self.cross_alignment = alignment;
        self
    }

    /// Store Scroll or Wrap packing for construction, preserving the actual
    /// control/scroll owners rather than creating another overflow mechanism.
    pub fn with_overflow(mut self, policy: ToolbarOverflow) -> Self {
        self.overflow = policy;
        self
    }

    /// Store raw EdgeInsets without new validation. Otherwise Layout uses
    /// the live Theme defaults, including stock Dark's 8 main and 5 cross inset.
    pub fn with_padding(mut self, padding: EdgeInsets) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Store between-group/direct-unit spacing. The stock Dark default is 8.
    /// This does not schedule an independent frame.
    ///
    /// # Panics
    ///
    /// Panics if `spacing` is nonfinite or negative.
    pub fn with_group_spacing(mut self, spacing: f32) -> Self {
        assert!(spacing.is_finite() && spacing >= 0.0);
        self.group_spacing = Some(spacing);
        self
    }

    /// Store the band fill treatment without changing child appearance or the
    /// separately chosen edge. A Solid color is stored without validation.
    pub fn with_appearance(mut self, appearance: ToolbarAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Explicitly select a boundary with `Some(edge)` or suppress it with `None`.
    /// This differs from an unset builder field, which uses the axis default;
    /// Transparent band fill does not itself suppress this edge.
    pub fn with_attached_edge(mut self, edge: Option<ToolbarEdge>) -> Self {
        self.edge = Some(edge);
        self
    }

    /// Consume the configured Toolbar and mount its real band/scroll/strip
    /// infrastructure under a valid parent in the owning tree's ordinary
    /// construction route. Add real groups/controls to the returned `content`.
    /// Required roles are wired once; the existing engine route seals them before
    /// first Layout. Callers need no private scroll wiring or manual sealing.
    pub fn mount(self, tree: &mut WidgetTree, parent: NodeId) -> MountedToolbar {
        let toolbar = tree.add_child(parent, Box::new(self), None, 0);
        Self::mount_infrastructure(tree, toolbar)
    }

    /// Shared post-root assembly; the sealed recipe may have supplied a reserved root.
    pub(crate) fn mount_infrastructure(tree: &mut WidgetTree, toolbar: NodeId) -> MountedToolbar {
        let host = tree.node(toolbar).unwrap().widget.as_any().downcast_ref::<Toolbar>().expect("Toolbar root");
        let axis = host.axis;
        let wrap = host.overflow == ToolbarOverflow::Wrap;
        let spacing = host.group_spacing;
        let cross_alignment = host.cross_alignment;

        let scroll = tree.add_child(toolbar, Box::new(ScrollArea::new_unwired().with_toolbar_sizing(axis)), None, 0);
        let content = tree.add_child(
            scroll,
            Box::new(ToolbarStrip {
                flex: Flex::toolbar(axis, wrap, 0.0).with_align_items(cross_alignment),
                spacing,
            }),
            None,
            0,
        );

        // Bind actual required roles once; normal sealing remains engine-owned.
        tree.node_mut(scroll)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(content);
        tree.node_mut(toolbar)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<Toolbar>()
            .unwrap()
            .scroll
            .set(scroll);

        MountedToolbar { toolbar, scroll, content }
    }
}

impl DeferredWiring for Toolbar {
    fn is_fully_wired(&self) -> bool {
        self.scroll.is_set()
    }

    fn seal(&mut self) {
        self.scroll.seal();
        self.sealed = true;
    }

    fn is_sealed(&self) -> bool {
        self.sealed
    }
}

impl WidgetDowncast for Toolbar {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Toolbar {
    fn hit_testable(&self) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let (main, cross) = cx.theme.toolbar_padding();
        let padding = self.padding.unwrap_or_else(|| {
            if self.axis == Axis::Horizontal {
                EdgeInsets {
                    left:   main,
                    right:  main,
                    top:    cross,
                    bottom: cross,
                }
            } else {
                EdgeInsets {
                    left:   cross,
                    right:  cross,
                    top:    main,
                    bottom: main,
                }
            }
        });

        let offer = shrink_constraints(constraints, Margins::zero(), Borders::none(), padding);
        let result = cx.layout_child_full(self.scroll.get(), offer);

        cx.set_child_rect(self.scroll.get(), RectF::new(padding.left, padding.top, result.size.width, result.size.height));

        LayoutResult::fit(constraints.constrain(Size::new(result.size.width + padding.left + padding.right, result.size.height + padding.top + padding.bottom)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        match self.appearance {
            ToolbarAppearance::Default => {
                if let Some(fill) = cx.theme.desktop_toolbar_fill() {
                    cx.scene.push_rect(rect, fill, 0, cx.scene_key);
                } else {
                    cx.scene
                        .push_gradient_rect(rect, 0.0, &cx.theme.toolbar_band_gradient(self.axis == Axis::Vertical), 0, cx.scene_key);
                }
            }
            ToolbarAppearance::Solid(color) => cx.scene.push_rect(rect, color, 0, cx.scene_key),
            ToolbarAppearance::Transparent => {}
        }

        // Fill and attachment are independent; unset and explicitly absent differ.
        let edge = self
            .edge
            .unwrap_or(Some(if self.axis == Axis::Horizontal { ToolbarEdge::Bottom } else { ToolbarEdge::Right }));

        if let Some(edge) = edge {
            let px = cx.one_px();
            let x = snap_to_physical(rect.x, cx.scale_factor);
            let y = snap_to_physical(rect.y, cx.scale_factor);
            let r = snap_to_physical(rect.right(), cx.scale_factor);
            let b = snap_to_physical(rect.bottom(), cx.scale_factor);

            let band = match edge {
                ToolbarEdge::Top => RectF::new(x, y, (r - x).max(0.0), px.min((b - y).max(0.0))),
                ToolbarEdge::Bottom => RectF::new(x, (b - px).max(y), (r - x).max(0.0), px.min((b - y).max(0.0))),
                ToolbarEdge::Left => RectF::new(x, y, px.min((r - x).max(0.0)), (b - y).max(0.0)),
                ToolbarEdge::Right => RectF::new((r - px).max(x), y, px.min((r - x).max(0.0)), (b - y).max(0.0)),
            };

            cx.scene.push_rect(band, cx.theme.colors.borders.subtle, 1, None);
        }
    }

    fn deferred_wiring(&self) -> Option<&dyn DeferredWiring> {
        Some(self)
    }

    fn deferred_wiring_mut(&mut self) -> Option<&mut dyn DeferredWiring> {
        Some(self)
    }
}

/// Private ordinary layout owner for the toolbar's actual direct children.
struct ToolbarStrip {
    /// Existing Flex owns ordered units, wrapping and group-boundary projection.
    flex: Flex,

    /// Optional override, otherwise resolved from the current Theme.
    spacing: Option<f32>,
}

impl WidgetDowncast for ToolbarStrip {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ToolbarStrip {
    fn hit_testable(&self) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.flex.id()
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        self.flex.set_spacing(self.spacing.unwrap_or_else(|| cx.theme.toolbar_group_spacing()));
        self.flex.layout(cx, constraints, children)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        self.flex.paint(cx, rect, children);
    }
}

/// Ordinary noninteractive group of real controls under one retained Flex.
///
/// Membership introduces no business/keyboard scope or exclusive selection.
/// `new` and `Default` use Horizontal, no explicit spacing and boundary None;
/// actual within-group spacing resolves from theme.spacing.s in Layout.
pub struct ToolbarGroup {
    /// Existing layout owner and actual retained group identity.
    flex: Flex,

    /// Optional within-group override, resolved against the current theme in Layout.
    spacing: Option<f32>,

    /// Leading boundary request consumed by the actual parent strip/Flex.
    boundary: ToolbarGroupBoundary,
}

impl Default for ToolbarGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl ToolbarGroup {
    /// Create a fresh Horizontal group with theme-derived spacing and no divider.
    pub fn new() -> Self {
        Self::with_axis(Axis::Horizontal)
    }

    /// Construct a fresh group on `axis`, with no explicit spacing and boundary
    /// None. This is an associated constructor, not a mutable-axis builder.
    pub fn with_axis(axis: Axis) -> Self {
        Self {
            flex:     Flex::toolbar(axis, false, 0.0),
            spacing:  None,
            boundary: ToolbarGroupBoundary::None,
        }
    }

    /// Store the within-group spacing override, preserving the group identity.
    /// Without it, Layout uses current theme.spacing.s.
    ///
    /// # Panics
    ///
    /// Panics if `spacing` is nonfinite or negative.
    pub fn with_spacing(mut self, spacing: f32) -> Self {
        assert!(spacing.is_finite() && spacing >= 0.0);
        self.spacing = Some(spacing);
        self
    }

    /// Store the leading boundary request for parent layout/paint projection.
    /// None and Gap retain ordinary inter-unit spacing without extra thickness.
    pub fn with_boundary(mut self, boundary: ToolbarGroupBoundary) -> Self {
        self.boundary = boundary;
        self
    }

    /// Report whether the parent should project this group's leading divider.
    pub(crate) fn has_divider(&self) -> bool {
        self.boundary == ToolbarGroupBoundary::Divider
    }
}

impl WidgetDowncast for ToolbarGroup {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ToolbarGroup {
    fn hit_testable(&self) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.flex.id()
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        self.flex.set_spacing(self.spacing.unwrap_or(cx.theme.spacing.s));
        self.flex.layout(cx, constraints, children)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        self.flex.paint(cx, rect, children);
    }
}
