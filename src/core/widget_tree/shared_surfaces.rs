//! Decoration of two closed, explicitly mounted surface relationships.
//! Membership belongs to the placing composition, never to proximity or Paint.

use super::*;
use crate::{
    core::{animation::Timeline, layout::Axis, paint::Color, theme::Theme},
    widgets::{flex::Flex, panel::Panel, split_pane::SplitPane, tab_bar::TabBar},
};

/// Decoration for the contact between the two declared panels of a split pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedEdgeRole {
    /// Use the first panel's fill on both sides of the contact and omit the ordinary separator.
    Joined,

    /// Keep each panel's contact fill and draw the ordinary separator on its declared owner.
    ///
    /// The separator excludes the real divider's visible footprint.
    Divided,
}

/// Which declared panel owns the ordinary separator of a divided contact.
///
/// The choice follows the declaration's participant order, independent of spatial order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeparatorOwner {
    /// The leading panel passed as `first` to [`SharedSurfaceEdge::split`].
    First,

    /// The trailing panel passed as `second` to [`SharedSurfaceEdge::split`].
    Second,
}

/// A declaration of shared decoration for a tab contact or a split contact.
///
/// The builders clone typed mount handles into the declaration. [`shared_surface`]
/// resolves those handles and binds the declaration to the existing composition.
#[derive(Clone)]
pub struct SharedSurfaceEdge(Binding);

#[derive(Clone)]
enum Binding {
    Tabs {
        owner:   WidgetHandle<Flex>,
        tabs:    WidgetHandle<TabBar>,
        panel:   WidgetHandle<Panel>,
        divider: Option<WidgetHandle<SplitPane>>,
        content: Option<WidgetHandle<Flex>>,
    },
    Split {
        split:     WidgetHandle<SplitPane>,
        first:     WidgetHandle<Panel>,
        second:    WidgetHandle<Panel>,
        role:      SharedEdgeRole,
        separator: SeparatorOwner,
    },
}

impl SharedSurfaceEdge {
    /// Declare a top contact between a `TabBar` and a framed content `Panel`
    /// placed as siblings under the `owner` Flex.
    ///
    /// At the visible contact, the panel's top edge supplies the ordinary
    /// separator outside the selected tab face.
    pub fn tabs(owner: &WidgetHandle<Flex>, tabs: &WidgetHandle<TabBar>, panel: &WidgetHandle<Panel>) -> Self {
        Self(Binding::Tabs {
            owner:   owner.clone(),
            tabs:    tabs.clone(),
            panel:   panel.clone(),
            divider: None,
            content: None,
        })
    }

    /// Declare an internal contact between the `tabs` and `content`, siblings
    /// under the enclosing `panel`'s actual `owner` child.
    ///
    /// The tab bar rail provides the internal separator. The panel retains its
    /// fill and perimeter.
    pub fn tabs_in_panel(owner: &WidgetHandle<Flex>, tabs: &WidgetHandle<TabBar>, panel: &WidgetHandle<Panel>, content: &WidgetHandle<Flex>) -> Self {
        Self(Binding::Tabs {
            owner:   owner.clone(),
            tabs:    tabs.clone(),
            panel:   panel.clone(),
            divider: None,
            content: Some(content.clone()),
        })
    }

    /// Add or replace the optional divider for a tab contact.
    ///
    /// This option applies only to tab declarations. At binding, the divider
    /// must be mounted within the contact's subtree and have its own split
    /// declaration. Its boundary runs interrupt the tab contact decoration.
    pub fn with_divider(mut self, divider: &WidgetHandle<SplitPane>) -> Self {
        if let Binding::Tabs { divider: slot, .. } = &mut self.0 {
            *slot = Some(divider.clone());
        }
        self
    }

    /// Declare contact between the actual leading and trailing panels of `split`.
    ///
    /// Pass the leading panel as `first` and the trailing panel as `second`.
    /// The prepared contact includes the existing gutter. For a divided contact,
    /// `separator` selects which declared panel owns the ordinary separator.
    pub fn split(
        split: &WidgetHandle<SplitPane>,
        first: &WidgetHandle<Panel>,
        second: &WidgetHandle<Panel>,
        role: SharedEdgeRole,
        separator: SeparatorOwner,
    ) -> Self {
        Self(Binding::Split {
            split: split.clone(),
            first: first.clone(),
            second: second.clone(),
            role,
            separator,
        })
    }
}

/// A failure to bind a shared-surface declaration to the current tree.
#[derive(Debug, PartialEq, Eq)]
pub enum SharedSurfaceError {
    /// A declared participant handle failed to resolve.
    Access(WidgetAccessError),

    /// Layout authority or the Paint phase is active.
    WrongPhase,

    /// The placement failed its relationship checks, or the owner is missing,
    /// has recorded layout constraints, or already holds a declaration.
    InvalidPlacement,
}

impl std::fmt::Display for SharedSurfaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SharedSurfaceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Access(e) => Some(e),
            _ => None,
        }
    }
}

/// Bind an explicit shared-surface declaration to its existing composition owner.
///
/// Bind before the owner receives its first layout constraints. The declared
/// mounts, parent relationships, and child roles must match the current tree.
/// Each owner can hold one shared-surface declaration.
///
/// # Errors
///
/// Returns [`SharedSurfaceError::WrongPhase`] during active Layout or Paint,
/// [`SharedSurfaceError::Access`] when a declared handle fails to resolve, or
/// [`SharedSurfaceError::InvalidPlacement`] when placement or owner admission fails.
pub fn shared_surface(tree: &mut WidgetTree, edge: SharedSurfaceEdge) -> Result<(), SharedSurfaceError> {
    use crate::core::rect_authority::{is_layout_authority_active, is_paint_phase_active};

    if is_layout_authority_active() || is_paint_phase_active() {
        return Err(SharedSurfaceError::WrongPhase);
    }

    let owner = edge
        .0
        .qualify(tree)
        .map_err(SharedSurfaceError::Access)?
        .ok_or(SharedSurfaceError::InvalidPlacement)?;

    if tree.node(owner).is_none_or(|n| n.last_constraints.is_some() || n.shared_surface.is_some()) {
        return Err(SharedSurfaceError::InvalidPlacement);
    }

    // Retain the concrete owner mount for later preparation.
    let mount = tree.concrete_mount(tree.node(owner).unwrap().id).unwrap();
    tree.node_mut(owner).unwrap().shared_surface = Some(Box::new(edge));
    tree.shared_surface_owners.push(mount);
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rects {
    data: [RectF; 16],
    len:  usize,
}

impl Default for Rects {
    fn default() -> Self {
        Self {
            data: [RectF::zero(); 16],
            len:  0,
        }
    }
}

impl Rects {
    fn translate(&mut self, scroll: (f32, f32)) {
        for r in &mut self.data[..self.len] {
            *r = r.translate(scroll.0, scroll.1);
        }
    }
    pub(crate) fn add(&mut self, r: RectF) {
        if r.width > 0.0 && r.height > 0.0 && [r.x, r.y, r.width, r.height].into_iter().all(f32::is_finite) {
            assert!(self.len < self.data.len(), "bounded shared-surface contact");
            self.data[self.len] = r;
            self.len += 1;
        }
    }
    pub(crate) fn iter(&self) -> impl Iterator<Item = RectF> + '_ {
        self.data[..self.len].iter().copied()
    }
    pub(crate) fn subtract(&mut self, cut: RectF) {
        let old = *self;
        self.len = 0;
        for r in old.iter() {
            let Some(i) = r.intersection(&cut) else {
                self.add(r);
                continue;
            };

            // Retain the nonoverlapping strips around the intersection.
            self.add(RectF::new(r.x, r.y, r.width, i.y - r.y));
            self.add(RectF::new(r.x, i.bottom(), r.width, r.bottom() - i.bottom()));
            self.add(RectF::new(r.x, i.y, i.x - r.x, i.height));
            self.add(RectF::new(i.right(), i.y, r.right() - i.right(), i.height));
        }
    }
}

/// Immutable per-surface input. Two independent composition slots permit a tab
/// contact and a split contact on the same Panel without a graph or inheritance.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct PanelContact {
    pub cuts:            Rects,
    pub gutter:          Rects,
    pub separators:      Rects,
    pub fill:            Color,
    pub separator_color: Color,
    pub scale:           f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct TabsContact {
    pub rail_cuts: Rects,
    pub joined:    Rects,
    pub fill:      Color,
    pub scroll:    (f32, f32),
    pub scale:     f32,
}

/// Clip the existing complete decoration, rather than painting over a sealed
/// border/shadow. All rectangles are half-open in the same snapped device basis.
pub(crate) fn decoration_regions(bounds: RectF, contacts: &[Option<PanelContact>; 2]) -> (Rects, Rects) {
    let mut allowed = Rects::default();
    allowed.add(bounds);
    for contact in contacts.iter().flatten() {
        for cut in contact.cuts.iter() {
            allowed.subtract(cut);
        }
    }

    // Derive the omitted region from the remaining decoration.
    let mut omitted = Rects::default();
    omitted.add(bounds);
    for r in allowed.iter() {
        omitted.subtract(r);
    }

    (allowed, omitted)
}

fn snapped(r: RectF, scale: f32) -> RectF {
    let x = (r.x * scale).round() / scale;
    let y = (r.y * scale).round() / scale;
    RectF::new(x, y, (r.right() * scale).round() / scale - x, (r.bottom() * scale).round() / scale - y)
}

struct Geometry {
    rect:              RectF,
    paint_rect:        RectF,
    clip:              RectF,
    cumulative_scroll: (f32, f32),
}

fn geometry(tree: &WidgetTree, node: NodeId, scale: f32, visual: &crate::core::layout_transition::InterpolatedVisualRects) -> Option<Geometry> {
    if !tree.participates_in_frame(node) {
        return None;
    }

    // Contact preparation uses scrolled geometry. Divider preparation receives the paint rectangle.
    let geometry = tree.own_presentation_geometry(node, scale)?;
    let paint_rect = visual.get(&tree.node(node)?.id).copied().unwrap_or(geometry.rect);
    Some(Geometry {
        rect: paint_rect.translate(-geometry.cumulative_scroll.0, -geometry.cumulative_scroll.1),
        paint_rect,
        clip: geometry.clip,
        cumulative_scroll: geometry.cumulative_scroll,
    })
}

impl Binding {
    fn qualify(&self, tree: &WidgetTree) -> Result<Option<NodeId>, WidgetAccessError> {
        match self {
            Self::Tabs {
                owner,
                tabs,
                panel,
                divider,
                content,
            } => {
                let owner = tree.resolve_widget(owner)?;
                let tabs = tree.resolve_widget(tabs)?;
                let panel = tree.resolve_widget(panel)?;

                // A nested contact is placed under the panel's actual child.
                let contact = if let Some(content) = content {
                    let contact = tree.resolve_widget(content)?;
                    let surface = tree.node(panel).unwrap().widget.as_any().downcast_ref::<Panel>().unwrap();
                    if surface.child != owner || tree.node(owner).unwrap().parent != Some(panel) || tree.node(contact).unwrap().parent != Some(owner) {
                        return Ok(None);
                    }
                    contact
                } else {
                    panel
                };

                if tree.node(tabs).unwrap().parent != Some(owner) || tree.node(contact).unwrap().parent != Some(owner) {
                    return Ok(None);
                }

                // A divider at the tab contact must already own a split declaration in that subtree.
                if let Some(split) = divider {
                    let split = tree.resolve_widget(split)?;
                    if !tree.is_descendant_or_same(split, contact)
                        || !tree
                            .node(split)
                            .unwrap()
                            .shared_surface
                            .as_ref()
                            .is_some_and(|e| matches!(e.0, Binding::Split { .. }))
                    {
                        return Ok(None);
                    }
                }

                Ok(Some(owner))
            }
            Self::Split { split, first, second, .. } => {
                let root = tree.resolve_widget(split)?;
                let first = tree.resolve_widget(first)?;
                let second = tree.resolve_widget(second)?;
                let split = tree.node(root).unwrap().widget.as_any().downcast_ref::<SplitPane>().unwrap();
                Ok((split.leading == first
                    && split.trailing == second
                    && tree.node(first).unwrap().parent == Some(root)
                    && tree.node(second).unwrap().parent == Some(root))
                .then_some(root))
            }
        }
    }

    fn prepare(&self, tree: &mut WidgetTree, theme: &Theme, scale: f32, timeline: &Timeline, visual: &crate::core::layout_transition::InterpolatedVisualRects) {
        match self {
            Self::Tabs {
                owner,
                tabs,
                panel,
                divider,
                content,
            } => {
                let (Ok(t), Ok(p)) = (tree.resolve_widget(tabs), tree.resolve_widget(panel)) else {
                    self.clear(tree);
                    return;
                };

                let mut tab_input = None;
                let mut panel_input = None;
                let contact = content.as_ref().and_then(|h| tree.resolve_widget(h).ok()).unwrap_or(p);
                if let (Some(tg), Some(pg)) = (geometry(tree, t, scale, visual), geometry(tree, contact, scale, visual)) {
                    let bar = tree.node(t).unwrap().widget.as_any().downcast_ref::<TabBar>().unwrap();
                    let surface = tree.node(p).unwrap().widget.as_any().downcast_ref::<Panel>().unwrap();
                    let tr = snapped(tg.rect, scale);
                    let pr = snapped(if content.is_some() { pg.rect } else { surface.surface_rect(pg.rect) }, scale);

                    // Require consecutive placement and top contact in both layout and snapped geometry.
                    let rel_t = tree.get_rect(t).unwrap();
                    let rel_p = tree.get_rect(contact).unwrap();
                    let placing = tree
                        .resolve_widget(owner)
                        .ok()
                        .is_some_and(|o| tree.node(t).unwrap().next_sibling == Some(contact) && tree.node(contact).unwrap().parent == Some(o));
                    if placing && (content.is_some() || surface.margin.top == 0.0) && rel_t.bottom() == rel_p.y && tr.bottom() == pr.y {
                        if let Some(contact) = tr
                            .intersection(&RectF::new(pr.x, tr.y, pr.width, tr.height))
                            .and_then(|r| r.intersection(&tg.clip))
                        {
                            // Round the visible contact span inward within both clips.
                            let left = (contact.x.max(pg.clip.x) * scale).ceil() / scale;
                            let right = (contact.right().min(pg.clip.right()) * scale).floor() / scale;
                            if right > left && pg.clip.y <= pr.y && tg.clip.bottom() >= tr.bottom() {
                                let fill = if content.is_some() { surface.surface_fill(theme) } else { surface.top_contact_fill(theme) };
                                let mut ti = TabsContact {
                                    fill,
                                    scale,
                                    scroll: tg.cumulative_scroll,
                                    ..Default::default()
                                };
                                let mut pi = PanelContact {
                                    fill,
                                    separator_color: surface.surface_border(theme),
                                    scale,
                                    ..Default::default()
                                };

                                let reach = surface.shadow_reach(theme).max(theme.radii.l);
                                let stroke = (theme.borders.b1 * scale).round() / scale;
                                pi.cuts.add(RectF::new(left, pr.y - reach, right - left, reach + theme.borders.b1));
                                if content.is_none() {
                                    ti.rail_cuts.add(RectF::new(left, tr.bottom() - 1.0 / scale, right - left, 1.0 / scale));
                                }
                                pi.separators.add(RectF::new(left, pr.y, right - left, stroke));

                                // Open the ordinary seam at the selected tab face.
                                if let Some(face) = bar
                                    .selected_contact_span(tg.rect, scale, theme.ordinary_tab_bar())
                                    .and_then(|r| r.intersection(&RectF::new(left, tr.bottom() - 1.0 / scale, right - left, 1.0 / scale)))
                                {
                                    ti.joined.add(face);
                                    pi.cuts.add(RectF::new(face.x, pr.y, face.width, theme.radii.l.max(theme.borders.b1)));
                                    ti.rail_cuts.add(face);
                                    pi.separators.subtract(RectF::new(face.x, pr.y, face.width, stroke));
                                }

                                // Leave the registered split's boundary runs clear through the tab contact.
                                if let Some(split) = divider.as_ref().and_then(|h| tree.resolve_widget(h).ok()) {
                                    let widget = tree.node(split).unwrap().widget.as_any().downcast_ref::<SplitPane>().unwrap();
                                    for footprint in widget.shared_boundary_runs().iter() {
                                        ti.rail_cuts.add(footprint);
                                        ti.joined.subtract(footprint);
                                        pi.separators.subtract(footprint);
                                    }
                                }

                                // Map the contact rectangles back to their retained fragments' paint coordinates.
                                ti.rail_cuts.translate(tg.cumulative_scroll);
                                ti.joined.translate(tg.cumulative_scroll);
                                pi.cuts.translate(pg.cumulative_scroll);
                                pi.gutter.translate(pg.cumulative_scroll);
                                pi.separators.translate(pg.cumulative_scroll);
                                tab_input = Some(ti);
                                if content.is_none() {
                                    panel_input = Some(pi);
                                }
                            }
                        }
                    }
                }

                set_tabs(tree, t, tab_input);
                set_panel(tree, p, 0, panel_input);
            }
            Self::Split {
                split,
                first,
                second,
                role,
                separator,
            } => {
                let (Ok(s), Ok(a), Ok(b)) = (tree.resolve_widget(split), tree.resolve_widget(first), tree.resolve_widget(second)) else {
                    self.clear(tree);
                    return;
                };

                let mut a_input = None;
                let mut b_input = None;

                // Prepare the real divider before deriving shared decoration for the panels.
                tree.node(s)
                    .unwrap()
                    .widget
                    .as_any()
                    .downcast_ref::<SplitPane>()
                    .unwrap()
                    .set_shared_separator_runs(Default::default());
                let data = geometry(tree, s, scale, visual).map(|g| {
                    let split = tree.node(s).unwrap().widget.as_any().downcast_ref::<SplitPane>().unwrap();
                    split.prepare_shared_divider(g.paint_rect, g.clip, g.cumulative_scroll, scale, timeline, theme)
                });
                if data == Some(true) {
                    tree.mark_paint_dirty(s)
                }

                if data.is_none()
                    && tree
                        .node(s)
                        .unwrap()
                        .widget
                        .as_any()
                        .downcast_ref::<SplitPane>()
                        .unwrap()
                        .clear_shared_divider()
                {
                    tree.mark_paint_dirty(s)
                }

                if let (Some(_), Some(ag), Some(bg)) = (data, geometry(tree, a, scale, visual), geometry(tree, b, scale, visual)) {
                    let split = tree.node(s).unwrap().widget.as_any().downcast_ref::<SplitPane>().unwrap();
                    if !split.placement().collapsed {
                        let pa = tree.node(a).unwrap().widget.as_any().downcast_ref::<Panel>().unwrap();
                        let pb = tree.node(b).unwrap().widget.as_any().downcast_ref::<Panel>().unwrap();
                        let ar = snapped(pa.surface_rect(ag.rect), scale);
                        let br = snapped(pb.surface_rect(bg.rect), scale);
                        let horizontal = split.shared_axis() == Axis::Horizontal;
                        let (lo, hi, a_before) = if if horizontal { ar.x < br.x } else { ar.y < br.y } { (ar, br, true) } else { (br, ar, false) };

                        // Intersect the panels' cross-axis spans within both clips.
                        let start = if horizontal {
                            lo.y.max(hi.y).max(ag.clip.y).max(bg.clip.y)
                        } else {
                            lo.x.max(hi.x).max(ag.clip.x).max(bg.clip.x)
                        };
                        let end = if horizontal {
                            lo.bottom().min(hi.bottom()).min(ag.clip.bottom()).min(bg.clip.bottom())
                        } else {
                            lo.right().min(hi.right()).min(ag.clip.right()).min(bg.clip.right())
                        };
                        let (near, far) = if horizontal { (lo.right(), hi.x) } else { (lo.bottom(), hi.y) };

                        // The facing material edges must reach their unsnapped presentation bounds.
                        let raw_a = pa.surface_rect(ag.rect);
                        let raw_b = pb.surface_rect(bg.rect);
                        let raw_contact = if horizontal {
                            if a_before {
                                raw_a.right() == ag.rect.right() && raw_b.x == bg.rect.x
                            } else {
                                raw_b.right() == bg.rect.right() && raw_a.x == ag.rect.x
                            }
                        } else if a_before {
                            raw_a.bottom() == ag.rect.bottom() && raw_b.y == bg.rect.y
                        } else {
                            raw_b.bottom() == bg.rect.bottom() && raw_a.y == ag.rect.y
                        };
                        if raw_contact && end > start && far >= near {
                            let fill = pa.surface_fill(theme);
                            let mut ai = PanelContact {
                                fill,
                                separator_color: theme.colors.borders.default,
                                scale,
                                ..Default::default()
                            };
                            let mut bi = PanelContact {
                                fill: if *role == SharedEdgeRole::Joined { fill } else { pb.surface_fill(theme) },
                                separator_color: theme.colors.borders.default,
                                scale,
                                ..Default::default()
                            };

                            // Replace the facing decoration at the contact, including the gutter.
                            let reach = pa.shadow_reach(theme).max(pb.shadow_reach(theme));
                            let cut_near = if horizontal {
                                RectF::new(near - theme.radii.l, start, theme.radii.l + reach, end - start)
                            } else {
                                RectF::new(start, near - theme.radii.l, end - start, theme.radii.l + reach)
                            };
                            let cut_far = if horizontal {
                                RectF::new(far - reach, start, reach + theme.radii.l, end - start)
                            } else {
                                RectF::new(start, far - reach, end - start, reach + theme.radii.l)
                            };
                            ai.cuts.add(if a_before { cut_near } else { cut_far });
                            bi.cuts.add(if a_before { cut_far } else { cut_near });
                            let gutter = if horizontal {
                                RectF::new(near, start, far - near, end - start)
                            } else {
                                RectF::new(start, near, end - start, far - near)
                            };
                            ai.gutter.add(gutter);

                            // Give one declared panel the ordinary separator outside the real divider footprint.
                            if *role == SharedEdgeRole::Divided {
                                let mut ordinary = Rects::default();
                                if let Some(axis) = split.shared_divider_geometry() {
                                    ordinary.add(if horizontal {
                                        RectF::new(axis.x, start, axis.width, end - start)
                                    } else {
                                        RectF::new(start, axis.y, end - start, axis.height)
                                    });
                                }

                                if let Some(visible) = split.shared_divider_footprint() {
                                    ordinary.subtract(visible)
                                }
                                if *separator == SeparatorOwner::First {
                                    ai.separators = ordinary
                                } else {
                                    bi.separators = ordinary
                                }
                            }

                            // Expose the combined separator runs to tab contacts before remapping the panel inputs.
                            let mut through = ai.separators;
                            for r in bi.separators.iter() {
                                through.add(r)
                            }
                            split.set_shared_separator_runs(through);

                            ai.cuts.translate(ag.cumulative_scroll);
                            ai.gutter.translate(ag.cumulative_scroll);
                            ai.separators.translate(ag.cumulative_scroll);
                            bi.cuts.translate(bg.cumulative_scroll);
                            bi.gutter.translate(bg.cumulative_scroll);
                            bi.separators.translate(bg.cumulative_scroll);
                            a_input = Some(ai);
                            b_input = Some(bi);
                        }
                    }
                }

                set_panel(tree, a, 1, a_input);
                set_panel(tree, b, 1, b_input);
            }
        }
    }

    fn clear(&self, tree: &mut WidgetTree) {
        match self {
            Self::Tabs { tabs, panel, .. } => {
                if let Ok(t) = tree.resolve_widget(tabs) {
                    set_tabs(tree, t, None)
                }

                if let Ok(p) = tree.resolve_widget(panel) {
                    set_panel(tree, p, 0, None)
                }
            }
            Self::Split { split, first, second, .. } => {
                if let Ok(s) = tree.resolve_widget(split) {
                    if tree
                        .node(s)
                        .unwrap()
                        .widget
                        .as_any()
                        .downcast_ref::<SplitPane>()
                        .unwrap()
                        .clear_shared_divider()
                    {
                        tree.mark_paint_dirty(s)
                    }
                }

                for h in [first, second] {
                    if let Ok(p) = tree.resolve_widget(h) {
                        set_panel(tree, p, 1, None)
                    }
                }
            }
        }
    }
}

fn set_panel(tree: &mut WidgetTree, node: NodeId, slot: usize, value: Option<PanelContact>) {
    if tree
        .node(node)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<Panel>()
        .unwrap()
        .set_surface_contact(slot, value)
    {
        tree.mark_paint_dirty(node)
    }
}

fn set_tabs(tree: &mut WidgetTree, node: NodeId, value: Option<TabsContact>) {
    if tree
        .node(node)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<TabBar>()
        .unwrap()
        .set_surface_contact(value)
    {
        tree.mark_paint_dirty(node)
    }
}

impl WidgetTree {
    pub(crate) fn prepare_shared_surfaces(
        &mut self,
        root: NodeId,
        theme: &Theme,
        scale: f32,
        timeline: &Timeline,
        visual: &crate::core::layout_transition::InterpolatedVisualRects,
    ) {
        let mut owners = std::mem::take(&mut self.shared_surface_owners);

        // Prepare registered splits first so tab contacts see the current divider runs.
        for split_pass in [true, false] {
            for mount in &owners {
                let Some(owner) = self
                    .find_by_id(mount.owner())
                    .filter(|n| self.concrete_mount(mount.owner()).as_ref() == Some(mount) && self.is_descendant_or_same(*n, root))
                else {
                    continue;
                };

                let Some(edge) = self.node_mut(owner).unwrap().shared_surface.take() else {
                    continue;
                };

                if matches!(edge.0, Binding::Split { .. }) != split_pass {
                    self.node_mut(owner).unwrap().shared_surface = Some(edge);
                    continue;
                }

                // Restore declarations that still qualify and clear decoration for those that fail.
                if edge.0.qualify(self).ok().flatten() == Some(owner) {
                    edge.0.prepare(self, theme, scale, timeline, visual);
                    self.node_mut(owner).unwrap().shared_surface = Some(edge)
                } else {
                    edge.0.clear(self)
                }
            }
        }

        // Keep registrations for the surviving declarations on their original mounts.
        owners.retain(|m| {
            self.find_by_id(m.owner())
                .is_some_and(|n| self.concrete_mount(m.owner()).as_ref() == Some(m) && self.node(n).unwrap().shared_surface.is_some())
        });
        self.shared_surface_owners = owners;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::composition::{flex, mount, panel, widget},
        model::tab_bar::tab_bar_sink,
    };

    #[test]
    fn shared_surfaces_binding_checks_exact_mounts_roles_and_phase_without_rewiring() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let owner = tree.widget_handle::<Flex>(root).unwrap();
        let tabs = mount(&mut tree, root, widget(TabBar::new(tab_bar_sink())).capture()).unwrap();
        let (surface, ()) = mount(&mut tree, root, panel(flex(Flex::column(), ()))).unwrap();
        let edge = SharedSurfaceEdge::tabs(&owner, &tabs, &surface);
        let before = tree.children(root);
        let mut foreign = WidgetTree::new();
        foreign.create_root(Box::new(Flex::column()), None, 0);
        assert_eq!(shared_surface(&mut foreign, edge.clone()), Err(SharedSurfaceError::Access(WidgetAccessError::WrongTree)));
        {
            let _guard = crate::core::rect_authority::LayoutAuthorityGuard::enter();
            assert_eq!(shared_surface(&mut tree, edge.clone()), Err(SharedSurfaceError::WrongPhase));
        }
        {
            let _guard = crate::core::rect_authority::PaintAuthorityGuard::enter();
            assert_eq!(shared_surface(&mut tree, edge.clone()), Err(SharedSurfaceError::WrongPhase));
        }
        let other_owner = mount(&mut tree, root, flex(Flex::row(), ()).capture()).unwrap().0;
        assert_eq!(shared_surface(&mut tree, SharedSurfaceEdge::tabs(&other_owner, &tabs, &surface)), Err(SharedSurfaceError::InvalidPlacement));
        shared_surface(&mut tree, edge.clone()).unwrap();
        assert_eq!(shared_surface(&mut tree, edge.clone()), Err(SharedSurfaceError::InvalidPlacement));
        assert_eq!(&tree.children(root)[..2], &before);
        tree.remove_node(tree.resolve_widget(&tabs).unwrap());
        assert_eq!(shared_surface(&mut tree, edge), Err(SharedSurfaceError::Access(WidgetAccessError::RetiredMount)));
        tree.prepare_shared_surfaces(root, &Theme::light(), 1.0, &Timeline::new(), &Default::default());
        assert!(tree.shared_surface_owners.is_empty());
        assert!(tree.resolve_widget(&surface).is_ok(), "invalid relationship retires no participant");
    }
}
