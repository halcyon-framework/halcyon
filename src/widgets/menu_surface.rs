//! Shared prepared menu geometry and qualified interaction under HAL-223.
//!
//! Admitted transient hosts prepare the active root/cascade after layout settlement;
//! retained hosts prepare a flat projection in widget-local coordinates. Paint
//! consumes the corresponding immutable projection. Index/path intent stays with
//! [`MenuSurface`], while action execution, Capture and routing keep their
//! existing owners. Construction alone grants no generic overlay capability.

use std::cell::{Cell, RefCell};

use crate::{
    core::{
        event::{Event, KeyCode, PointerButton, PointerEventKind, PointerId},
        icon::{IconId, IconSize},
        math::{Point, RectF},
        paint::{Color, LAYER_OVERLAY},
        text_engine::TextEngine,
        theme::Theme,
        widget::{EventContext, PaintContext},
        widget_tree::OverlayHitRegion,
    },
    model::{
        menu_item::{MenuItem, MenuItemId},
        menu_surface::MenuSurface,
    },
    runtime::actions::ActionMark,
    utils::id::TreeWidgetId,
};

mod presentation;
mod retained_input;

pub(super) const DESKTOP_MENU_EDGE_GAP: f32 = 3.0;
pub(super) const DESKTOP_MENU_OUTLINE_WIDTH: f32 = 1.0;

/// Use only spare room on the host's already chosen side.
pub(super) fn dropdown_edge_clearance(available: f32, full_height: f32) -> f32 {
    DESKTOP_MENU_EDGE_GAP.min((available - full_height).max(0.0))
}

/// Keep a detached root's shadow on its side of the trigger. A no-fit
/// overlapping root retains the host's existing viewport-only shadow clip.
pub(super) fn dropdown_shadow_clip(viewport: RectF, trigger: RectF, popup: RectF) -> RectF {
    let top = if popup.y >= trigger.bottom() { trigger.bottom().max(viewport.y) } else { viewport.y };
    let bottom = if popup.bottom() <= trigger.y { trigger.y.min(viewport.bottom()) } else { viewport.bottom() };
    RectF::new(viewport.x, top, viewport.width, (bottom - top).max(0.0))
}

const SEPARATOR_HEIGHT: f32 = 7.0;
const MENU_ROW_HEIGHT_MIN: f32 = 24.0;
const MENU_PADDING_X_MIN: f32 = 8.0;
const DEPTH_STRIDE: u32 = 8;

/// Inputs qualifying a finalized geometry projection for one root session.
#[derive(Clone, Copy, PartialEq)]
struct ProjectionKey {
    /// Current complete-path projection revision.
    revision: u64,

    /// Root show-session identity.
    session: u64,

    /// Revision of effective row membership/presentation.
    item_projection_revision: u64,

    /// Requested logical root origin.
    anchor: (f32, f32),

    /// Natural minimum-width preference shared across measured levels.
    min_width: f32,

    /// Actual logical host rectangle used as pointer-coordinate basis.
    owner: RectF,

    /// Admitted logical window viewport for clamping and clipping.
    viewport: RectF,

    /// Font size used for current measurement and content.
    font: crate::core::text_engine::UiText,

    /// Current effective row-height minimum.
    row_height: f32,

    /// Current effective horizontal padding.
    padding_x: f32,

    /// Vertical space between a panel edge and its action rows.
    padding_y: f32,

    /// Whether root placement follows actual dropdown trigger edges.
    dropdown_root: bool,
}

impl ProjectionKey {
    /// Compares geometry-relevant inputs while allowing revision-only refresh.
    fn same_geometry(self, other: Self) -> bool {
        Self {
            revision: other.revision,
            item_projection_revision: other.item_projection_revision,
            ..self
        } == other
    }
}

/// One finalized panel and its row/slot/child-placement geometry.
struct LevelProjection {
    /// Natural panel rectangle, clipped externally by the viewport.
    rect: RectF,

    /// Actual row rectangles including separators.
    rows: Vec<RectF>,

    /// Checked local depth-band base above all parent content.
    z: u32,

    /// Original parent branch index qualifying this path prefix.
    parent_index: Option<usize>,

    /// Whether disclosure gutters are reserved for this level.
    has_branches: bool,

    /// Level-wide authored icon-column width.
    leading_icon_width: f32,

    /// Independent level-wide provider-mark column width.
    leading_mark_width: f32,

    /// Prospective child placements also used by disclosure artwork.
    children: Vec<Option<ChildPlacement>>,
}

/// Prepared prospective child placement, shared by disclosure artwork and opening.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ChildPlacement {
    /// Natural child rectangle at its resolved viewport-bounded origin.
    rect: RectF,

    /// Whether disclosure and child expansion are left-facing.
    left: bool,
}

/// Complete finalized chain, admitted under one projection key.
struct MenuProjection {
    /// Inputs under which these immutable panel geometries were prepared.
    key: ProjectionKey,

    /// Root-to-deepest finalized panel sequence.
    levels: Vec<LevelProjection>,
}

/// Exact leaf press identity; no current hit may replace this original subject.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Press {
    /// Original root-session identity at Down.
    session: u64,

    /// Original activation qualification revision.
    revision: u64,

    /// Original level in the admitted active path.
    level: usize,

    /// Original row index within that level.
    index: usize,

    /// Original enabled leaf identity; never a successor hit.
    id: MenuItemId,

    /// Actual pointer that armed the leaf.
    pointer: PointerId,
}

/// Shared prepared menu painter and pointer/key interaction adapter.
///
/// Existing transient and retained hosts prepare current geometry at their
/// respective layout boundaries before paint or input. Transient painting
/// publishes overlay hit sidecars and clips natural menu dimensions to the
/// window viewport; retained painting stays in the widget's in-flow rectangle.
/// Neither path derives placement from the legacy paint arguments.
///
/// Pointer activation requires the same session, activation revision, pointer and
/// enabled leaf on release. The first exit disarms the press; hover may navigate
/// branches immediately, but never emits an action. This adapter does not acquire
/// keyboard authority or execute application commands.
pub struct MenuSurfaceOverlay {
    /// Finalized geometry replaced only by the admitted preparation seam.
    projection: RefCell<Option<MenuProjection>>,

    /// Optional exact press identity, disarmed by exit or stale qualification.
    active_press: Cell<Option<Press>>,

    retained_hover: Cell<Option<usize>>,
}

impl MenuSurfaceOverlay {
    /// Creates an overlay with no prepared projection or armed pointer press.
    ///
    /// The caller still needs an admitted menu host and current preparation; this
    /// constructor does not register overlay hits, open a menu or grant input access.
    pub fn new() -> Self {
        Self {
            projection:     RefCell::new(None),
            active_press:   Cell::new(None),
            retained_hover: Cell::new(None),
        }
    }

    /// Clears only local press qualification, without requesting capture effects.
    pub(crate) fn reset_press(&self) {
        self.active_press.set(None);
    }

    /// Clears an actual armed press and requests ordinary pointer release when needed.
    pub(crate) fn cancel_pointer_press(&self, cx: &mut EventContext) {
        if self.active_press.replace(None).is_some() {
            cx.release_pointer();
        }
    }

    /// Measures natural root/child size and independent mark/icon/hint/disclosure columns.
    fn measure_items(
        text: &mut dyn TextEngine,
        theme: &Theme,
        items: &[MenuItem],
        min_width: f32,
        mark: impl Fn(MenuItemId) -> ActionMark,
    ) -> (f32, f32, f32, f32) {
        let font = theme.typography.font_size;
        let request = theme.ui_body(font);
        let height = theme.list_geom.row_height_min.max(MENU_ROW_HEIGHT_MIN);
        let (padding_x, padding_y) = theme.menu_padding();
        let padding = padding_x.max(MENU_PADDING_X_MIN);

        let mut width = min_width;
        let mut total = 2.0 * padding_y;

        let leading_icon_width = if items.iter().any(|item| matches!(item, MenuItem::ActionRow { icon: Some(_), .. })) {
            font + 6.0
        } else {
            0.0
        };

        let leading_mark_width = if items
            .iter()
            .any(|item| matches!(item, MenuItem::ActionRow { id, .. } if mark(*id) != ActionMark::None))
        {
            font + 6.0
        } else {
            0.0
        };

        let gutters = if items.iter().any(|item| matches!(item, MenuItem::ActionRow { submenu: Some(_), .. })) {
            2.0 * (IconSize::S.logical_px() + 8.0)
        } else {
            0.0
        };

        for item in items {
            match item {
                MenuItem::ActionRow { label, shortcut, .. } => {
                    let hint = shortcut.as_ref().map_or(0.0, |s| request.measure(text, s).0 + 16.0);
                    width = width.max(request.measure(text, label).0 + leading_mark_width + leading_icon_width + hint + gutters + padding * 2.0);
                    total += height;
                }
                MenuItem::Separator => total += SEPARATOR_HEIGHT,
            }
        }

        (width, total, leading_icon_width, leading_mark_width)
    }

    /// Measures the root menu's natural rectangle at the supplied logical origin.
    ///
    /// Uses current theme/text metrics, marks and the minimum-width preference. This
    /// helper neither clamps to a viewport nor prepares/registers a popup projection;
    /// it does not include descendant panels in the returned rectangle.
    pub fn compute_popup_rect(text: &mut dyn TextEngine, theme: &Theme, surface: &MenuSurface, anchor: (f32, f32), min_width: f32) -> RectF {
        let (width, height, _, _) = Self::measure_items(text, theme, surface.items(), min_width, |id| surface.action_mark(id));
        RectF::new(anchor.0, anchor.1, width, height)
    }

    /// Prepares geometry through the closed shared-host seam after actual layout settlement.
    ///
    /// Equal session/path/geometry retains the projection without allocating or waking.
    pub(crate) fn prepare(
        &self,
        text: &mut dyn TextEngine,
        theme: &Theme,
        surface: &MenuSurface,
        anchor: (f32, f32),
        min_width: f32,
        owner: RectF,
        viewport: RectF,
    ) -> bool {
        self.prepare_root(text, theme, surface, anchor, min_width, owner, viewport, false)
    }

    /// Prepares a dropdown root with current trigger-edge and above/below placement.
    pub(crate) fn prepare_dropdown(
        &self,
        text: &mut dyn TextEngine,
        theme: &Theme,
        surface: &MenuSurface,
        min_width: f32,
        owner: RectF,
        viewport: RectF,
    ) -> bool {
        self.prepare_root(text, theme, surface, (owner.x, owner.bottom()), min_width, owner, viewport, true)
    }

    /// Chooses right/left by actual available extent and clamps the natural child origin.
    fn child_placement(parent: RectF, row: RectF, width: f32, height: f32, padding_y: f32, viewport: RectF) -> ChildPlacement {
        let right_space = viewport.right() - parent.right();
        let left_space = parent.x - viewport.x;
        let left = width > right_space && (width <= left_space || left_space > right_space);
        let x = if left { parent.x - width } else { parent.right() };

        ChildPlacement {
            rect: RectF::new(
                x.max(viewport.x).min((viewport.right() - width).max(viewport.x)),
                (row.y - padding_y).max(viewport.y).min((viewport.bottom() - height).max(viewport.y)),
                width,
                height,
            ),
            left,
        }
    }

    /// Finalizes root and child geometry from current session, metrics and viewport.
    #[allow(clippy::too_many_arguments)]
    fn prepare_root(
        &self,
        text: &mut dyn TextEngine,
        theme: &Theme,
        surface: &MenuSurface,
        anchor: (f32, f32),
        min_width: f32,
        owner: RectF,
        viewport: RectF,
        dropdown_root: bool,
    ) -> bool {
        let mut current = self.projection.borrow_mut();

        // Retire unusable/closed geometry before testing reuse or building a new path.
        if !surface.is_open() || surface.items().is_empty() || viewport.width <= 0.0 || viewport.height <= 0.0 {
            self.reset_press();
            return current.take().is_some();
        }

        let (padding_x, padding_y) = theme.menu_padding();
        let key = ProjectionKey {
            revision: surface.projection_revision(),
            session: surface.session(),
            item_projection_revision: surface.item_projection_revision(),
            anchor,
            min_width,
            owner,
            viewport,
            font: theme.ui_body(theme.typography.font_size),
            row_height: theme.list_geom.row_height_min.max(MENU_ROW_HEIGHT_MIN),
            padding_x: padding_x.max(MENU_PADDING_X_MIN),
            padding_y,
            dropdown_root,
        };

        // Equal preparation is quiescent; changed geometry or activation identity disarms input.
        if current.as_ref().is_some_and(|p| p.key == key) {
            return false;
        }

        // Preserve an armed press only across the same geometry and activation qualification.
        if current.as_ref().is_none_or(|p| !p.key.same_geometry(key))
            || self
                .active_press
                .get()
                .is_some_and(|press| press.session != key.session || press.revision != surface.activation_revision())
        {
            self.reset_press();
        }

        let mut levels: Vec<LevelProjection> = Vec::with_capacity(surface.level_count());
        for level in 0..surface.level_count() {
            // Bound every panel's depth band before emitting geometry at that depth.
            let Some(z) = u32::try_from(level)
                .ok()
                .and_then(|v| v.checked_mul(DEPTH_STRIDE))
                .and_then(|v| LAYER_OVERLAY.checked_add(v))
                .filter(|v| v.checked_add(6).is_some())
            else {
                break;
            };

            let items = surface.items_at_level(level);
            let mark = |id| surface.action_mark(id);
            let (width, height, leading_icon_width, leading_mark_width) = Self::measure_items(text, theme, items, min_width, mark);
            let (mut x, mut y) = anchor;

            if level > 0 {
                let parent = &levels[level - 1];
                let Some(placement) = surface.parent_index(level).and_then(|index| parent.children.get(index)).copied().flatten() else {
                    break;
                };
                x = placement.rect.x;
                y = placement.rect.y;
            } else if dropdown_root {
                if x + width > viewport.right() {
                    x = owner.right() - width;
                }

                let below = viewport.bottom() - owner.bottom();
                let above = owner.y - viewport.y;
                let down = height <= below || !(height <= above || above > below);
                let gap = dropdown_edge_clearance(if down { below } else { above }, height);
                y = if down { owner.bottom() + gap } else { owner.y - height - gap };
            }

            // Preserve natural content size; the window clip truthfully handles no-fit geometry.
            x = x.max(viewport.x).min((viewport.right() - width).max(viewport.x));
            y = y.max(viewport.y).min((viewport.bottom() - height).max(viewport.y));
            let rect = RectF::new(x, y, width, height);

            let rows = Self::row_rects(items, rect, key.row_height, key.padding_y);

            let children = items
                .iter()
                .zip(&rows)
                .map(|(item, row)| match item {
                    MenuItem::ActionRow {
                        submenu: Some(child),
                        disabled: false,
                        ..
                    } if !child.is_empty() => {
                        let (width, height, _, _) = Self::measure_items(text, theme, child, min_width, mark);
                        // Align the actual first row. The child's outer padding
                        // stays inside its measured, viewport-clamped rectangle.
                        Some(Self::child_placement(rect, *row, width, height, key.padding_y, viewport))
                    }
                    _ => None,
                })
                .collect();

            levels.push(LevelProjection {
                rect,
                rows,
                z,
                parent_index: surface.parent_index(level),
                has_branches: items.iter().any(|item| matches!(item, MenuItem::ActionRow { submenu: Some(_), .. })),
                leading_icon_width,
                leading_mark_width,
                children,
            });
        }

        *current = Some(MenuProjection { key, levels });

        true
    }

    /// Checks for an open surface with a current nonempty prepared chain.
    pub(crate) fn window_popup_open(&self, surface: &MenuSurface) -> bool {
        surface.is_open()
            && self
                .projection
                .borrow()
                .as_ref()
                .is_some_and(|p| p.key.revision == surface.projection_revision() && !p.levels.is_empty())
    }

    /// Paints the current prepared transient menu chain and registers its actual hit sidecars.
    ///
    /// Requires the same current surface projection; a missing/stale projection or
    /// closed surface emits nothing. Legacy anchor/minimum-width/owner-rect/widget-rect
    /// arguments are ignored for preparation. Natural panel sizes are preserved and
    /// clipped by the actual admitted viewport, with strict per-depth local Z.
    pub fn paint(
        &self,
        cx: &mut PaintContext,
        surface: &MenuSurface,
        _anchor: (f32, f32),
        _min_width: f32,
        owner: TreeWidgetId,
        _owner_abs_rect: Option<RectF>,
        _widget_rect: RectF,
    ) {
        let projection = self.projection.borrow();
        // Paint requires the current finalized revision and a still-open surface.
        let Some(p) = projection.as_ref().filter(|p| p.key.revision == surface.projection_revision()) else {
            return;
        };

        // An explicitly closed surface cannot publish sidecars or menu primitives.
        if !surface.is_open() {
            return;
        }

        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect:       p.key.viewport,
            owner_abs_rect: p.key.owner,
            widget_id:      owner,
        });

        cx.scene.begin_clip(p.key.viewport, None);
        for (level, geometry) in p.levels.iter().enumerate() {
            cx.register_overlay_hit_region(OverlayHitRegion {
                abs_rect:       geometry.rect.intersection(&p.key.viewport).unwrap_or(RectF::zero()),
                owner_abs_rect: p.key.owner,
                widget_id:      owner,
            });

            let z = geometry.z;
            let shadows = &cx.theme.shadows;
            if shadows.popup_alpha > 0.0 {
                let clip_trigger = level == 0 && p.key.dropdown_root && cx.theme.desktop_menu();
                if clip_trigger {
                    cx.scene.begin_clip(dropdown_shadow_clip(p.key.viewport, p.key.owner, geometry.rect), None);
                }
                cx.scene.push_shadow(
                    geometry.rect,
                    0.0,
                    crate::core::paint::ShadowMode::Drop,
                    (0.0, shadows.popup_offset_y),
                    0.0,
                    shadows.popup_blur,
                    Color::from_srgb(0.0, 0.0, 0.0, shadows.popup_alpha),
                    z,
                    None,
                );
                if clip_trigger {
                    cx.scene.end_clip();
                }
            }

            self.paint_level(cx, surface, &p.key, level, geometry, (0.0, 0.0));
        }
        cx.scene.end_clip();
    }

    /// Finds the deepest qualified current row using the prepared visible path prefix.
    fn hit(&self, surface: &MenuSurface, point: Point) -> Option<(usize, usize)> {
        let projection = self.projection.borrow();
        let p = projection
            .as_ref()
            .filter(|p| surface.is_active() && p.key.session == surface.session() && p.key.item_projection_revision == surface.item_projection_revision())?;

        // The visible viewport is the outer hit boundary; deeper current levels take priority.
        if !p.key.viewport.contains(point) {
            return None;
        }

        for (level, geometry) in p.levels.iter().enumerate().rev() {
            // Motion can open/replace a logical child before the next frame.
            // The unchanged prepared parent prefix remains authoritative;
            // a new or retired child never inherits another path's geometry.
            if level >= surface.level_count() || !(1..=level).all(|depth| p.levels[depth].parent_index == surface.parent_index(depth)) {
                continue;
            }

            if geometry.rect.contains(point) {
                return geometry
                    .rows
                    .iter()
                    .position(|row| row.contains(point) && (!surface.is_retained() || row.y >= geometry.rect.y && row.bottom() <= geometry.rect.bottom()))
                    .map(|index| (level, index));
            }
        }

        None
    }

    /// Converts owner-local compatibility coordinates to window-logical coordinates.
    fn window_point(&self, local: (f32, f32)) -> Point {
        let projection = self.projection.borrow();
        let owner = projection.as_ref().map_or(RectF::zero(), |p| p.key.owner);
        Point::new(owner.x + local.0, owner.y + local.1)
    }

    /// Tests a local point against the prepared clipped chain.
    pub(crate) fn contains_local_point(&self, local: (f32, f32)) -> bool {
        let point = self.window_point(local);
        self.projection
            .borrow()
            .as_ref()
            .is_some_and(|p| p.key.viewport.contains(point) && p.levels.iter().any(|level| level.rect.contains(point)))
    }

    /// Resets prior press, dismisses outside hits, and arms only a primary enabled leaf.
    fn down(&self, surface: &mut MenuSurface, point: Point, primary: bool, pointer: PointerId) -> bool {
        self.down_hit(surface, self.hit(surface, point), primary, pointer)
    }

    pub(super) fn down_hit(&self, surface: &mut MenuSurface, hit: Option<(usize, usize)>, primary: bool, pointer: PointerId) -> bool {
        if surface.is_retained() && !self.permits_pointer(pointer) {
            return false;
        }
        self.reset_press();
        let Some((level, index)) = hit else {
            if surface.is_retained() {
                self.clear_retained_hover();
            } else {
                surface.dismiss();
            }
            return true;
        };

        if surface.is_retained() {
            self.retained_hover.set(
                matches!(
                    surface.items_at_level(level).get(index),
                    Some(MenuItem::ActionRow {
                        disabled: false,
                        submenu: None,
                        ..
                    })
                )
                .then_some(index),
            );
        } else {
            surface.hover_at_level(level, Some(index));
        }

        if primary
            && let Some(MenuItem::ActionRow {
                id,
                disabled: false,
                submenu: None,
                ..
            }) = surface.items_at_level(level).get(index)
        {
            self.active_press.set(Some(Press {
                session: surface.session(),
                revision: surface.activation_revision(),
                level,
                index,
                id: *id,
                pointer,
            }));
        }

        true
    }

    /// Consumes the pending press and activates only its exact qualified primary release.
    fn up(&self, surface: &mut MenuSurface, point: Point, primary: bool, pointer: PointerId) -> bool {
        self.up_hit(surface, self.hit(surface, point), primary, pointer)
    }

    pub(super) fn up_hit(&self, surface: &mut MenuSurface, hit: Option<(usize, usize)>, primary: bool, pointer: PointerId) -> bool {
        if surface.is_retained() && !self.permits_pointer(pointer) {
            return false;
        }
        let press = self.active_press.replace(None);

        // Releasing cannot substitute another pointer, session, revision or leaf.
        if primary
            && let Some(press) = press
            && press.session == surface.session()
            && press.revision == surface.activation_revision()
            && press.pointer == pointer
            && hit == Some((press.level, press.index))
            && matches!(surface.items_at_level(press.level).get(press.index),
                Some(MenuItem::ActionRow { id, disabled: false, submenu: None, .. }) if *id == press.id)
        {
            surface.activate_at_level(press.level, press.index);
        }

        true
    }

    /// Applies hover/path navigation and permanently disarms a press on its first exit.
    fn motion(&self, surface: &mut MenuSurface, point: Point) -> bool {
        self.motion_hit(surface, self.hit(surface, point))
    }

    pub(super) fn motion_hit(&self, surface: &mut MenuSurface, hit: Option<(usize, usize)>) -> bool {
        if let Some(press) = self.active_press.get()
            && (press.session != surface.session() || press.revision != surface.activation_revision() || hit != Some((press.level, press.index)))
        {
            self.reset_press();
        }

        if surface.is_retained() {
            self.retained_hover.set(hit.and_then(|(level, index)| {
                matches!(
                    surface.items_at_level(level).get(index),
                    Some(MenuItem::ActionRow {
                        disabled: false,
                        submenu: None,
                        ..
                    })
                )
                .then_some(index)
            }));
        } else if let Some((level, index)) = hit {
            surface.hover_at_level(level, Some(index));
        } else {
            surface.clear_hover();
        }

        true
    }

    /// Handles a compatibility mouse Down in prepared-owner-local coordinates.
    ///
    /// Admitted input clears any previous press. A transient hit updates its path;
    /// a retained hit updates local hover. Only primary Down on an enabled leaf arms
    /// activation. An outside hit dismisses a transient surface or clears retained
    /// hover. Retained input from a competing pointer leaves the armed press unchanged.
    /// True reports consumption rather than action selection.
    pub fn handle_pointer_down(&self, surface: &mut MenuSurface, local: (f32, f32), primary: bool) -> bool {
        self.down(surface, self.window_point(local), primary, PointerId::MOUSE)
    }

    /// Handles a compatibility mouse Up in prepared-owner-local coordinates.
    ///
    /// Consumes the pending press when its pointer is admitted. Only a primary release
    /// on the same live session, revision, pointer and enabled leaf activates; stale or
    /// disarmed input emits nothing. True reports consumption rather than command success.
    pub fn handle_pointer_up(&self, surface: &mut MenuSurface, local: (f32, f32), primary: bool) -> bool {
        self.up(surface, self.window_point(local), primary, PointerId::MOUSE)
    }

    /// Handles compatibility mouse motion in prepared-owner-local coordinates.
    ///
    /// Updates the delegated hover/path and disarms an armed press on the first exit
    /// or qualification change. Returning to the leaf does not rearm it.
    pub fn handle_pointer_move(&self, surface: &mut MenuSurface, local: (f32, f32)) -> bool {
        self.motion(surface, self.window_point(local))
    }

    /// Handles a key Down already admitted to this menu by its input owner.
    ///
    /// Escape clears press state and dismisses only a currently open surface, even
    /// when navigation is false. With navigation enabled, Up/Down move the highlight,
    /// Left/Right traverse transient cascades, and Enter/Space activate the highlight.
    /// Retained input ignores Left/Right path navigation. Handled keys return
    /// `Some(true)`, others `None`. This helper does not establish keyboard Capture
    /// or authorize a raw shortcut route.
    pub fn handle_key_down(&self, surface: &mut MenuSurface, key: KeyCode, navigation: bool) -> Option<bool> {
        match key {
            KeyCode::Escape if surface.is_open() => {
                self.reset_press();
                surface.dismiss();
                Some(true)
            }
            KeyCode::Down if navigation => {
                self.reset_press();
                surface.navigate_highlight(true);
                Some(true)
            }
            KeyCode::Up if navigation => {
                self.reset_press();
                surface.navigate_highlight(false);
                Some(true)
            }
            KeyCode::Right if navigation && !surface.is_retained() => {
                self.reset_press();
                surface.navigate_right();
                Some(true)
            }
            KeyCode::Left if navigation && !surface.is_retained() => {
                self.reset_press();
                surface.navigate_left();
                Some(true)
            }
            KeyCode::Enter | KeyCode::Space if navigation => {
                self.reset_press();
                surface.select_highlighted();
                Some(true)
            }
            _ => None,
        }
    }

    /// Adapts already-qualified events to shared menu interaction.
    ///
    /// Pointer Down/Up/Move preserve the actual pointer ID and use window-logical
    /// global coordinates for transient menus or widget-local coordinates for retained
    /// lists. Retained Enter/Space repeats are consumed without activation; other key
    /// Down events delegate to [`Self::handle_key_down`]. Unsupported events return
    /// `None`. EventContext capture effects remain with the existing host adapter.
    pub fn handle_event(&self, surface: &mut MenuSurface, event: &Event, navigation: bool) -> Option<bool> {
        match event {
            Event::Pointer(pe) if pe.kind == PointerEventKind::Down => Some(self.down(
                surface,
                if surface.is_retained() {
                    Point::new(pe.local_pos.0, pe.local_pos.1)
                } else {
                    Point::new(pe.global_pos.0, pe.global_pos.1)
                },
                pe.button == Some(PointerButton::Primary),
                pe.id,
            )),
            Event::Pointer(pe) if pe.kind == PointerEventKind::Up => Some(self.up(
                surface,
                if surface.is_retained() {
                    Point::new(pe.local_pos.0, pe.local_pos.1)
                } else {
                    Point::new(pe.global_pos.0, pe.global_pos.1)
                },
                pe.button == Some(PointerButton::Primary),
                pe.id,
            )),
            Event::Pointer(pe) if pe.kind == PointerEventKind::Move => Some(self.motion(
                surface,
                if surface.is_retained() {
                    Point::new(pe.local_pos.0, pe.local_pos.1)
                } else {
                    Point::new(pe.global_pos.0, pe.global_pos.1)
                },
            )),
            Event::Key(key) if key.is_down => {
                if surface.is_retained() && key.is_repeat && matches!(key.key_code, KeyCode::Enter | KeyCode::Space) {
                    Some(true)
                } else {
                    self.handle_key_down(surface, key.key_code, navigation)
                }
            }
            _ => None,
        }
    }

    /// Returns the last prepared root panel's natural width, or zero without a projection.
    ///
    /// This cache accessor alone does not establish current-session admission.
    pub fn cached_popup_width(&self) -> f32 {
        self.projection.borrow().as_ref().and_then(|p| p.levels.first()).map_or(0.0, |p| p.rect.width)
    }

    /// Observes actual visual/press changes and preserves the real pointer session owner.
    pub(crate) fn handle_event_observed(&self, cx: &mut EventContext, surface: &mut MenuSurface, event: &Event, navigation: bool) -> (Option<bool>, bool) {
        let before = (surface.visual_revision(), self.active_press.get());
        let reply = self.handle_event(surface, event, navigation);
        self.settle_pointer_press(cx, event, before.1);

        (reply, before != (surface.visual_revision(), self.active_press.get()))
    }

    fn settle_pointer_press(&self, cx: &mut EventContext, event: &Event, before: Option<Press>) {
        // Acquire/release only the real pointer session associated with this qualified press.
        if matches!(event, Event::Pointer(pe)
            if pe.kind == PointerEventKind::Down && pe.button == Some(PointerButton::Primary))
            && self.active_press.get().is_some()
        {
            // Keep the real press owner through InputFusion's drag lowering,
            // including the first motion outside the admitted leaf.
            cx.capture_pointer(PointerButton::Primary);
        } else if before.is_some() && self.active_press.get().is_none() {
            cx.release_pointer();
        }
    }

    /// Returns the last prepared root panel's natural height, or zero without a projection.
    ///
    /// This cache accessor alone does not establish current-session admission.
    pub fn cached_popup_height(&self) -> f32 {
        self.projection.borrow().as_ref().and_then(|p| p.levels.first()).map_or(0.0, |p| p.rect.height)
    }

    /// Returns the union of actual viewport-clipped prepared panels, or zero.
    pub(crate) fn chain_bounds(&self) -> RectF {
        let projection = self.projection.borrow();

        let Some(projection) = projection.as_ref() else {
            return RectF::zero();
        };

        projection
            .levels
            .iter()
            .filter_map(|level| level.rect.intersection(&projection.key.viewport))
            .reduce(|a, b| {
                let x = a.x.min(b.x);
                let y = a.y.min(b.y);
                RectF::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
            })
            .unwrap_or(RectF::zero())
    }
}

// Closed shared MenuSurface hosts, never a generic overlay escape capability.
/// Recognizes only the existing closed set of shared-menu host widgets.
pub(crate) fn is_host(widget: &dyn crate::core::widget::Widget) -> bool {
    let widget = widget.as_any();
    widget.is::<crate::widgets::dropdown_menu::DropdownMenu>()
        || widget.is::<crate::widgets::popup_menu::PopupMenu>()
        || widget.is::<crate::widgets::context_menu::ContextMenu>()
        || widget.is::<crate::widgets::menu_bar::MenuBar>()
        || widget.is::<crate::widgets::breadcrumbs::Breadcrumbs>()
}

/// Dispatches preparation only to the actual admitted shared host family.
pub(crate) fn prepare_widget(widget: &dyn crate::core::widget::Widget, text: &mut dyn TextEngine, theme: &Theme, owner: RectF, viewport: RectF) -> bool {
    macro_rules! prepare { ($($family:path),+) => { $(
        if let Some(host) = widget.as_any().downcast_ref::<$family>() {
            return host.prepare_menu_surface(text, theme, owner, viewport);
        }
    )+ }; }
    prepare!(
        crate::widgets::dropdown_menu::DropdownMenu,
        crate::widgets::popup_menu::PopupMenu,
        crate::widgets::context_menu::ContextMenu,
        crate::widgets::menu_bar::MenuBar,
        crate::widgets::breadcrumbs::Breadcrumbs
    );

    false
}

// Only an explicitly retired menu publishes this post-layout interaction work.
pub(crate) fn take_capture_retirement(widget: &dyn crate::core::widget::Widget) -> bool {
    widget
        .as_any()
        .downcast_ref::<crate::widgets::breadcrumbs::Breadcrumbs>()
        .is_some_and(|host| host.take_capture_retirement())
}

/// Queries actual prepared visibility through the same closed host family.
pub(crate) fn window_popup_open(widget: &dyn crate::core::widget::Widget) -> bool {
    macro_rules! open { ($($family:path),+) => { $(
        if let Some(host) = widget.as_any().downcast_ref::<$family>() { return host.window_menu_open(); }
    )+ }; }
    open!(
        crate::widgets::dropdown_menu::DropdownMenu,
        crate::widgets::popup_menu::PopupMenu,
        crate::widgets::context_menu::ContextMenu,
        crate::widgets::menu_bar::MenuBar,
        crate::widgets::breadcrumbs::Breadcrumbs
    );

    false
}

#[cfg(test)]
mod directional_tests {
    use super::*;
    use crate::platform::font_manager_text_engine::FontManagerTextEngine;
    use std::rc::Rc;

    #[test]
    fn menu_surface_dropdown_shadow_clip_preserves_side_offset_and_overlap() {
        let viewport = RectF::new(-17.5, 31.25, 201.0, 300.0);
        let trigger = RectF::new(24.75, 121.5, 64.0, 26.0);
        for gap in [0.0, 0.75, 3.0] {
            let below = RectF::new(17.25, trigger.bottom() + gap, 120.0, 67.0);
            let above = RectF::new(17.25, trigger.y - gap - 67.0, 120.0, 67.0);
            let down_clip = RectF::new(viewport.x, trigger.bottom(), viewport.width, viewport.bottom() - trigger.bottom());
            let up_clip = RectF::new(viewport.x, viewport.y, viewport.width, trigger.y - viewport.y);
            for (popup, expected) in [(below, down_clip), (above, up_clip)] {
                assert_eq!(dropdown_shadow_clip(viewport, trigger, popup), expected);
                assert_eq!(
                    dropdown_shadow_clip(viewport.translate(23.25, 7.5), trigger.translate(23.25, 7.5), popup.translate(23.25, 7.5)),
                    expected.translate(23.25, 7.5)
                );
            }
        }
        // A no-fit root may overlap its trigger; keep that existing policy.
        assert_eq!(dropdown_shadow_clip(viewport, trigger, RectF::new(12.5, 100.0, 120.0, 100.0)), viewport);
    }

    #[test]
    fn menu_surface_level_icon_column_measures_unchecked_labels_and_prospective_children() {
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let theme = Theme::light();
        let leaf = |id, label: &str, icon| MenuItem::ActionRow {
            id,
            label: label.into(),
            icon,
            shortcut: None,
            disabled: false,
            submenu: None,
        };
        let items = vec![leaf(1, "Task", Some(IconId::CHECK)), leaf(2, "The widest unchecked command", None)];
        let padding = theme.menu_padding().0.max(MENU_PADDING_X_MIN);
        let request = theme.ui_body(theme.typography.font_size);
        let expected = request.measure(&mut text, "The widest unchecked command").0 + theme.typography.font_size + 6.0 + padding * 2.0;
        let (width, _, leading, _) = MenuSurfaceOverlay::measure_items(&mut text, &theme, &items, 0.0, |_| ActionMark::None);
        assert_eq!(leading, theme.typography.font_size + 6.0);
        assert!((width - expected).abs() < 0.001);
        let flat = vec![leaf(3, "Plain command", None)];
        let (flat_width, _, leading, _) = MenuSurfaceOverlay::measure_items(&mut text, &theme, &flat, 0.0, |_| ActionMark::None);
        assert_eq!(leading, 0.0);
        assert!((flat_width - request.measure(&mut text, "Plain command").0 - padding * 2.0).abs() < 0.001);
        let overlay = MenuSurfaceOverlay::new();
        let mut surface = MenuSurface::new(Rc::new(Cell::new(None)));
        surface.show(vec![MenuItem::ActionRow {
            id:       4,
            label:    "Sort by".into(),
            icon:     None,
            shortcut: Some("Ctrl+S".into()),
            disabled: false,
            submenu:  Some(items),
        }]);
        let owner = RectF::new(400.0, 10.0, 70.0, 28.0);
        let viewport = RectF::new(0.0, 0.0, 800.0, 500.0);
        overlay.prepare_dropdown(&mut text, &theme, &surface, 0.0, owner, viewport);
        let prospective = overlay.projection.borrow().as_ref().unwrap().levels[0].children[0].unwrap();
        assert!((prospective.rect.width - expected).abs() < 0.001);
        surface.hover_at_level(0, Some(0));
        overlay.prepare_dropdown(&mut text, &theme, &surface, 0.0, owner, viewport);
        let projection = overlay.projection.borrow();
        let child = &projection.as_ref().unwrap().levels[1];
        assert_eq!(child.rect, prospective.rect);
        assert_eq!(child.leading_icon_width, theme.typography.font_size + 6.0);
        assert!(!child.has_branches, "ordinary icons do not reserve disclosure gutters");
    }

    fn branch() -> MenuItem {
        MenuItem::ActionRow {
            id:       1,
            label:    "Sort by".into(),
            icon:     None,
            shortcut: Some("Ctrl+S".into()),
            disabled: false,
            submenu:  Some(vec![MenuItem::ActionRow {
                id:       2,
                label:    "Due date".into(),
                icon:     Some(IconId::CHECK),
                shortcut: None,
                disabled: false,
                submenu:  None,
            }]),
        }
    }

    #[test]
    fn menu_surface_directional_preparation_keeps_root_and_prospective_child_in_agreement() {
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let theme = Theme::light();
        let overlay = MenuSurfaceOverlay::new();
        let mut surface = MenuSurface::new(Rc::new(Cell::new(None)));
        let viewport = RectF::new(0.0, 0.0, 1000.0, 500.0);
        for (owner, left, above) in [
            (RectF::new(300.0, 20.0, 70.0, 28.0), false, false),
            (RectF::new(920.0, 460.0, 70.0, 28.0), true, true),
        ] {
            surface.show(vec![branch()]);
            assert!(overlay.prepare_dropdown(&mut text, &theme, &surface, 120.0, owner, viewport));
            let (root, expected) = {
                let projection = overlay.projection.borrow();
                let root = &projection.as_ref().unwrap().levels[0];
                assert!(root.has_branches);
                let expected = root.children[0].unwrap();
                assert_eq!(expected.left, left);
                if left {
                    assert_eq!(root.rect.right(), owner.right());
                } else {
                    assert_eq!(root.rect.x, owner.x);
                }
                if above {
                    assert_eq!(root.rect.bottom(), owner.y - 3.0_f32.min((owner.y - viewport.y - root.rect.height).max(0.0)));
                } else {
                    assert_eq!(root.rect.y, owner.bottom() + 3.0_f32.min((viewport.bottom() - owner.bottom() - root.rect.height).max(0.0)));
                }
                (root.rect, expected)
            };
            surface.hover_at_level(0, Some(0));
            overlay.prepare_dropdown(&mut text, &theme, &surface, 120.0, owner, viewport);
            let projection = overlay.projection.borrow();
            let p = projection.as_ref().unwrap();
            assert_eq!(p.levels[0].rect, root, "opening never relocates the root");
            assert_eq!(p.levels[1].rect, expected.rect);
            assert_eq!(p.levels[0].children[0], Some(expected));
            drop(projection);
            assert!(!overlay.prepare_dropdown(&mut text, &theme, &surface, 120.0, owner, viewport));
        }
        let p = MenuSurfaceOverlay::child_placement(
            RectF::new(40.0, 0.0, 20.0, 30.0),
            RectF::new(40.0, 0.0, 20.0, 24.0),
            140.0,
            50.0,
            0.0,
            RectF::new(0.0, 0.0, 100.0, 80.0),
        );
        assert!(!p.left, "equal no-fit extents choose right");
        assert_eq!(p.rect.x, 0.0);
        let p = MenuSurfaceOverlay::child_placement(
            RectF::new(60.0, 0.0, 20.0, 30.0),
            RectF::new(60.0, 0.0, 20.0, 24.0),
            140.0,
            50.0,
            0.0,
            RectF::new(0.0, 0.0, 100.0, 80.0),
        );
        assert!(p.left, "larger available extent decides the truthful no-fit side");
    }

    #[test]
    fn desktop_chrome_menu_padding_aligns_child_rows_and_keeps_noncommands_inert() {
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let theme = Theme::dark();
        let overlay = MenuSurfaceOverlay::new();
        let output = Rc::new(Cell::new(None));
        let mut surface = MenuSurface::new(output.clone());
        let viewport = RectF::new(0.0, 0.0, 480.0, 320.0);

        for (x, y, left) in [(12.0, 20.0, false), (400.0, 278.0, true)] {
            let owner = RectF::new(x, y, 65.0, 24.0);
            surface.show(vec![branch(), MenuItem::Separator]);
            assert!(overlay.prepare_dropdown(&mut text, &theme, &surface, 120.0, owner, viewport));
            let (panel, invoking, separator, child) = {
                let projection = overlay.projection.borrow();
                let root = &projection.as_ref().unwrap().levels[0];
                (root.rect, root.rows[0], root.rows[1], root.children[0].unwrap())
            };
            assert_eq!(invoking.y - panel.y, 3.0);
            assert_eq!(panel.bottom() - separator.bottom(), 3.0);
            assert_eq!(invoking.height, 24.0);
            assert_eq!(separator.height, 7.0);
            assert_eq!(child.left, left);
            assert_eq!(child.rect.y + 3.0, invoking.y);
            assert!(child.rect.x >= viewport.x && child.rect.right() <= viewport.right());
            assert!(child.rect.y >= viewport.y && child.rect.bottom() <= viewport.bottom());
            assert_eq!(overlay.hit(&surface, Point::new(panel.center().x, panel.y + 1.0)), None);
            assert_eq!(overlay.hit(&surface, Point::new(panel.center().x, panel.bottom() - 1.0)), None);
            let separator_point = separator.center();
            overlay.down(&mut surface, separator_point, true, PointerId::MOUSE);
            overlay.up(&mut surface, separator_point, true, PointerId::MOUSE);
            assert_eq!(output.get(), None);
            assert!(surface.is_open());
            surface.hover_at_level(0, Some(0));
            assert!(overlay.prepare_dropdown(&mut text, &theme, &surface, 120.0, owner, viewport));
            let projection = overlay.projection.borrow();
            let opened = &projection.as_ref().unwrap().levels[1];
            assert_eq!(opened.rect, child.rect);
            assert_eq!(opened.rows[0].y, invoking.y);
        }
    }

    #[test]
    fn menu_surface_dropdown_clearance_uses_spare_room_before_rows_and_stale_press() {
        for theme in [Theme::dark(), Theme::light()] {
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let output = Rc::new(Cell::new(None));
            let mut surface = MenuSurface::new(output.clone());
            let overlay = MenuSurfaceOverlay::new();
            surface.show(vec![branch()]);
            let (_, height, _, _) = MenuSurfaceOverlay::measure_items(&mut text, &theme, surface.items(), 120.0, |_| ActionMark::None);
            for above in [false, true] {
                for spare in [0.0, 0.75, 2.5, 3.0, 19.25] {
                    let viewport = RectF::new(73.25, 115.5, 350.0, height + spare + 26.0);
                    let owner = RectF::new(91.5, if above { viewport.bottom() - 26.0 } else { viewport.y }, 150.25, 26.0);
                    assert!(overlay.prepare_dropdown(&mut text, &theme, &surface, 120.0, owner, viewport));
                    let panel = overlay.projection.borrow().as_ref().unwrap().levels[0].rect;
                    let expected = spare.min(3.0);
                    assert_eq!(panel.height, height);
                    assert_eq!(if above { owner.y - panel.bottom() } else { panel.y - owner.bottom() }, expected);
                    assert_eq!(panel.x, owner.x);
                    assert!(!overlay.prepare_dropdown(&mut text, &theme, &surface, 120.0, owner, viewport));
                    if expected > 0.0 {
                        let point = Point::new(owner.center().x, if above { owner.y - expected * 0.5 } else { owner.bottom() + expected * 0.5 });
                        assert_eq!(overlay.hit(&surface, point), None, "clearance is no item");
                    }
                }
            }
            let viewport = RectF::new(73.25, 115.5, 350.0, height - 1.0);
            let owner = RectF::new(91.5, viewport.y, 150.25, 26.0);
            overlay.prepare_dropdown(&mut text, &theme, &surface, 120.0, owner, viewport);
            let panel = overlay.projection.borrow().as_ref().unwrap().levels[0].rect;
            assert_eq!(panel.y, viewport.y);
            assert_eq!(panel.height, height, "no-fit preserves full natural content");
            assert_eq!(dropdown_edge_clearance(height - 1.0, height), 0.0);
            assert_eq!(output.get(), None);

            let leaf = || MenuItem::ActionRow {
                id:       803,
                label:    "Dispatch note".into(),
                icon:     None,
                shortcut: Some("Enter".into()),
                disabled: false,
                submenu:  None,
            };
            surface.show(vec![leaf()]);
            let viewport = RectF::new(73.25, 115.5, 350.0, 250.0);
            let owner = RectF::new(91.5, 126.0, 150.25, 26.0);
            overlay.prepare_dropdown(&mut text, &theme, &surface, 120.0, owner, viewport);
            let point = overlay.projection.borrow().as_ref().unwrap().levels[0].rows[0].center();
            overlay.down(&mut surface, point, true, PointerId::MOUSE);
            assert!(overlay.active_press.get().is_some());
            let moved = owner.translate(0.0, 0.75);
            overlay.prepare_dropdown(&mut text, &theme, &surface, 120.0, moved, viewport);
            assert!(overlay.active_press.get().is_none());
            let next = overlay.projection.borrow().as_ref().unwrap().levels[0].rows[0].center();
            overlay.up(&mut surface, next, true, PointerId::MOUSE);
            assert_eq!(output.get(), None);
            overlay.down(&mut surface, next, true, PointerId::MOUSE);
            overlay.up(&mut surface, next, true, PointerId::MOUSE);
            assert_eq!(output.get(), Some(803));
        }
    }
}
