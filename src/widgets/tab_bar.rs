//! Retained tab selection and explicitly authored document reorder for HAL219/HAL420.
//!
//! The application supplies checked [`TabEntries`] and projects its active [`TabId`].
//! [`TabBar`] publishes selection through [`TabBarSink`]; only the authored
//! horizontal composed role also uses [`TabReorderSink`]. Neither output changes
//! document order, content, lifetime or active state by itself.
//! The existing composition owns real Close controls and its ancestor viewport;
//! standalone strips retain their local overflow path. Framework routing and
//! the existing Timeline own input qualification and presentation motion.

use crate::{
    core::{
        animation::{Animation, Easing, TransitionHandle},
        event::{CancellationReason, Event, EventPhase, GestureKind, KeyCode, PointerButton, PointerEventKind, PointerId, PointerType},
        icon::IconId,
        layout::{Axis, Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        paint::{LAYER_CONTENT, LAYER_FOCUS, RoundedCorners},
        paragraph::TextStyle,
        theme::TabBarRecipe,
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::{
            NodeId,
            shared_surfaces::{Rects, TabsContact},
        },
    },
    model::tab_bar::{TabBarSink, TabReorderRequest, TabReorderSink},
    platform::font_manager::FontWeight,
    utils::id::WidgetInternalId,
};
use std::cell::RefCell;

/// Returns the existing physical-grid face inset for this scale and selected relief.
fn face_inset(face: RectF, scale: f32, active: bool) -> f32 {
    let pixel = 1.0 / scale;
    let bevel = snap_to_physical(1.5, scale).max(pixel);
    if active && face.width.min(face.height) > 2.0 * (pixel + bevel) { pixel + bevel } else { pixel }
}

/// Paints one horizontal face, including any current shared-surface contact and neighbor shade.
fn paint_tab_face(
    cx: &mut PaintContext,
    face: RectF,
    recipe: &TabBarRecipe,
    active: bool,
    surface: &crate::core::theme::TabBarFaceRecipe,
    active_neighbor_on_right: Option<bool>,
    contact: Option<&TabsContact>,
    base: u32,
) {
    let extent = face.width.min(face.height);
    if extent <= 0.0 {
        return;
    }

    let desktop = cx.theme.is_dark();
    let radius = if desktop { 2.0_f32 } else { 3.0_f32 }.min(extent * 0.5);
    let layer = base + 2;
    let pixel = cx.one_px();
    let bounds_at = |inset: f32| {
        // The bottom of every layer meets the rail at the same edge.
        RectF::new(face.x + inset, face.y + inset, face.width - 2.0 * inset, face.height - inset)
    };
    let corners_at = |inset: f32| {
        let upper = (radius - inset).max(0.0);
        RoundedCorners::new(upper, upper, 0.0, 0.0)
    };

    if let Some(contact) = contact.filter(|c| active && c.joined.iter().next().is_some()) {
        // The selection stripe follows the face's rounded top. Below it the
        // panel surface runs between the one-pixel sides to the open join.
        let crown = snap_to_physical(if desktop { 2.0 } else { 3.0 }, cx.scale_factor).max(pixel).min(face.height);
        let stripe = RectF::new(face.x, face.y, face.width, crown);
        cx.scene.begin_clip(face, Some(corners_at(0.0)));
        cx.scene.push_rect(face, cx.theme.colors.borders.strong, layer, None);
        cx.scene.end_clip();
        // Clip the rounded face to the stripe so its straight top stays
        // opaque and the cut below the two upper corners stays square.
        cx.scene.begin_clip(stripe, None);
        let selection = if desktop { cx.theme.desktop_selection_ink() } else { cx.theme.colors.accents.primary };
        cx.scene.push_rounded_rect(face, selection, RoundedCorners::uniform(radius), layer + 1, None);
        cx.scene.end_clip();
        let bounds = RectF::new(face.x + pixel, face.y + crown, face.width - 2.0 * pixel, face.height - crown);
        let mut ordinary = Rects::default();
        ordinary.add(bounds);
        for run in contact.joined.iter() {
            ordinary.subtract(RectF::new(run.x, bounds.y, run.width, run.bottom() - bounds.y));
        }
        for region in ordinary.iter() {
            cx.scene.begin_clip(region, None);
            cx.scene.push_rect(bounds, contact.fill, layer + 1, None);
            cx.scene.end_clip();
        }
        for run in contact.joined.iter() {
            // This is the face's own fill emission, not a patch over a rail
            // or border. Continue its geometry past the exact joined clip so
            // its antialias edge cannot shade the contact.
            let extended = RectF::new(bounds.x, bounds.y, bounds.width, run.bottom() - bounds.y + 2.0 * pixel);
            cx.scene.begin_clip(RectF::new(bounds.x, bounds.y, bounds.width, run.bottom() - bounds.y), None);
            cx.scene.begin_clip(RectF::new(run.x, bounds.y, run.width, run.bottom() - bounds.y), None);
            cx.scene.push_rect(extended, contact.fill, layer + 1, None);
            cx.scene.end_clip();
            cx.scene.end_clip();
        }

        return;
    }

    cx.scene.begin_clip(face, Some(corners_at(0.0)));
    cx.scene.push_rect(face, surface.edge, layer, None);
    cx.scene.end_clip();

    let graphite = cx.theme.is_dark();
    let bevel_width = if graphite { pixel } else { snap_to_physical(1.5, cx.scale_factor).max(pixel) };
    let has_bevel = recipe.selected_relief
        && if graphite {
            active && extent > 4.0 * pixel
        } else {
            face_inset(face, cx.scale_factor, active) > pixel
        };
    let (face_inset, face_layer) = if has_bevel {
        let bevel = bounds_at(pixel);
        // SPEC-HAL-012 INV-012-GRAPHITE-PIXELS. Re-clipping the bevel on
        // its own edge attenuates its only physical pixel. Clip the contour.
        if graphite {
            cx.scene.begin_clip(face, Some(corners_at(0.0)));
        } else {
            cx.scene.begin_clip(bevel, Some(corners_at(pixel)));
        }
        cx.scene.push_gradient_rect(bevel, 0.0, &recipe.selected_bevel, layer + 1, None);
        let upper_light = RectF::new(bevel.x, bevel.y, bevel.width, if graphite { pixel } else { 2.0 * bevel_width });
        cx.scene.push_gradient_rect(upper_light, 0.0, &recipe.selected_upper_light, layer + 2, None);
        cx.scene.end_clip();
        (pixel + bevel_width, layer + 3)
    } else {
        (pixel, layer + 1)
    };

    if extent > 2.0 * face_inset {
        let bounds = bounds_at(face_inset);
        cx.scene.begin_clip(bounds, Some(corners_at(face_inset)));
        cx.scene.push_gradient_rect(bounds, 0.0, &surface.face, face_layer, None);
        cx.scene.end_clip();
    }

    if desktop && active {
        let height = snap_to_physical(2.0, cx.scale_factor).min(face.height);
        // The contour owns the rounded corners. Clip along only the stripe
        // so the straight first pixel does not also get the contour mask.
        cx.scene.begin_clip(RectF::new(face.x, face.y, face.width, height), None);
        cx.scene
            .push_rounded_rect(face, cx.theme.desktop_selection_ink(), corners_at(0.0), layer + 4, None);
        cx.scene.end_clip();
    }

    if let Some(on_right) = active_neighbor_on_right.filter(|_| recipe.selected_relief && !graphite) {
        // The selected face casts a short contact shade onto the neighboring
        // face. The rail and the selected face keep their original bounds.
        let width = snap_to_physical(2.0, cx.scale_factor).max(pixel).min(face.width);
        let x = if on_right { face.right() - width } else { face.x };
        cx.scene.begin_clip(face, Some(corners_at(0.0)));
        cx.scene
            .push_gradient_rect(RectF::new(x, face.y, width, face.height), 0.0, &recipe.adjacent_shade[usize::from(on_right)], layer + 3, None);
        cx.scene.end_clip();
    }
}

/// Paints one vertical cell with stack-edge corners and the existing shared-row boundary rule.
fn paint_vertical_tab_face(
    cx: &mut PaintContext,
    face: RectF,
    recipe: &crate::core::theme::TabBarRecipe,
    active: bool,
    surface: &crate::core::theme::TabBarFaceRecipe,
    first: bool,
    last: bool,
) {
    if face.width <= 0.0 || face.height <= 0.0 {
        return;
    }

    let pixel = cx.one_px();
    let radius = if cx.theme.is_dark() { 2.0_f32 } else { 3.0_f32 }.min(face.width * 0.5).min(face.height * 0.5);
    let corners =
        |inset: f32| RoundedCorners::new(if first { (radius - inset).max(0.0) } else { 0.0 }, 0.0, if last { (radius - inset).max(0.0) } else { 0.0 }, 0.0);
    // Each shared row boundary belongs to its following row, exactly once.
    let bounds = |inset: f32| RectF::new(face.x + inset, face.y + inset, face.width - inset, face.height - inset - if last { pixel } else { 0.0 });
    cx.scene.begin_clip(face, Some(corners(0.0)));
    cx.scene.push_rect(face, surface.edge, LAYER_CONTENT + 2, None);
    cx.scene.end_clip();

    let bevel = if cx.theme.is_dark() { pixel } else { snap_to_physical(1.5, cx.scale_factor).max(pixel) };
    let inset = if recipe.selected_relief && active && face.width.min(face.height) > 2.0 * (pixel + bevel) {
        let inner = bounds(pixel);
        if cx.theme.is_dark() {
            cx.scene.begin_clip(face, Some(corners(0.0)));
        } else {
            cx.scene.begin_clip(inner, Some(corners(pixel)));
        }
        cx.scene.push_gradient_rect(inner, 0.0, &recipe.selected_bevel, LAYER_CONTENT + 3, None);
        cx.scene.push_gradient_rect(
            RectF::new(inner.x, inner.y, inner.width, if cx.theme.is_dark() { pixel } else { (2.0 * bevel).min(inner.height) }),
            0.0,
            &recipe.selected_upper_light,
            LAYER_CONTENT + 4,
            None,
        );
        cx.scene.end_clip();
        pixel + bevel
    } else {
        pixel
    };

    let inner = bounds(inset);
    if inner.width > 0.0 && inner.height > 0.0 {
        cx.scene.begin_clip(inner, Some(corners(inset)));
        cx.scene.push_gradient_rect(inner, 0.0, &surface.face, LAYER_CONTENT + 5, None);
        cx.scene.end_clip();
    }
    if cx.theme.is_dark() && active {
        let width = snap_to_physical(2.0, cx.scale_factor).max(pixel).min(face.width);
        cx.scene.begin_clip(RectF::new(face.x, face.y, width, face.height), None);
        cx.scene
            .push_rounded_rect(face, cx.theme.desktop_selection_ink(), corners(0.0), LAYER_CONTENT + 6, None);
        cx.scene.end_clip();
    }
}

/// Finds a bounded focus mark in physical pixels, returning logical geometry.
/// Caption clearance is tried first; the existing one-pixel fallback remains separate.
fn tab_focus_mark(face: RectF, clip: RectF, caption: RectF, center_y: f32, stroke: f32, scale: f32) -> Option<(RectF, RoundedCorners)> {
    // Work in physical pixels so snapping cannot consume either clearance.
    let left = ((face.x * scale).round() + 1.0).max((clip.x * scale).ceil());
    let right = ((face.right() * scale).round() - 1.0).min((clip.right() * scale).floor());
    let top = ((face.y * scale).round() + 1.0).max((clip.y * scale).ceil());
    let bottom = ((face.bottom() * scale).round() - 1.0).min((clip.bottom() * scale).floor());

    if right - left < 1.0 || bottom - top < 1.0 {
        return None;
    }

    let center_y = center_y * scale;
    let centered_height = (2.0 * (center_y - top).min(bottom - center_y)).floor();
    let preferred_diameter = (stroke * scale).round().max(2.0).min(centered_height).min(right - left);
    let caption_left = (caption.x * scale).floor();
    let caption_right = (caption.right() * scale).ceil();

    for (edge, reserve, leading) in [(caption_left, caption_left - left, true), (caption_right, right - caption_right, false)] {
        let gap = if reserve >= preferred_diameter + 3.0 { 3.0 } else { 1.0 };
        let diameter = preferred_diameter.min(reserve - gap);
        if diameter >= 2.0 {
            let x = if leading { (edge - gap - diameter).min(right - diameter) } else { (edge + gap).max(left) };
            let y = (center_y - diameter * 0.5).round();
            let size = diameter / scale;
            return Some((RectF::new(x / scale, y / scale, size, size), RoundedCorners::uniform(size * 0.5)));
        }
    }

    let above = (caption.y * scale).floor().min(bottom) - 1.0;
    let below = (caption.bottom() * scale).ceil().max(top);
    let y = if above >= top {
        above
    } else if below + 1.0 <= bottom {
        below
    } else {
        return None;
    };
    let width = (right - left).min(6.0);
    let x = (caption.center().x * scale - width * 0.5).round().clamp(left, right - width);

    Some((RectF::new(x / scale, y / scale, width / scale, 1.0 / scale), RoundedCorners::uniform(0.0)))
}

/// Caller-supplied identity for a tab, independent of caption or ordinal.
/// The public value is not issued or validated by the widget. Checked collections
/// reject duplicates; the application owns document/view meaning and lifetime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(
    /// Application-defined key carried unchanged by selection and reorder intents.
    pub u32,
);

/// Declared caption presentation; the retained label remains available in every mode.
/// Text is the default. Icon-bearing choices require an icon in checked entries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TabDisplay {
    /// Shows the label without an icon; this is the default display.
    #[default]
    Text,

    /// Shows only the icon while retaining the identifying label for semantic observation.
    Icon,

    /// Shows both the retained label and its supplied icon.
    TextAndIcon,
}

/// Application-prepared identity, caption and passive metadata for one tab.
/// Prepare a complete [`TabEntries`] before projection. A dirty mark has no separate
/// activation target; its explicit description conveys the caller's meaning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabEntry {
    /// Stable caller-defined identity; checked snapshots require uniqueness.
    pub id: TabId,

    /// Owned identifying caption, retained even for icon-only display.
    pub label: String,

    /// Optional framework icon, required for either icon-bearing display.
    pub icon: Option<IconId>,

    /// Whether this entry can be the roving target or emit selection.
    pub enabled: bool,

    /// Declared text/icon presentation, checked against icon presence.
    pub display: TabDisplay,

    /// Passive caller-defined dirty indication, requiring a nonblank description.
    pub dirty: bool,

    /// Optional explicit semantic description; a dirty entry requires nonempty trimmed text.
    pub description: Option<String>,
}

impl TabEntry {
    /// Retains the supplied identity and label with enabled text-only defaults.
    /// Icon/description start absent and dirty starts false. This does not validate
    /// identity uniqueness or install the entry in a live strip.
    pub fn new(id: TabId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            icon: None,
            enabled: true,
            display: TabDisplay::Text,
            dirty: false,
            description: None,
        }
    }
}

/// First typed refusal while preparing a complete owned TabEntries snapshot.
/// Each variant identifies the offending tab. Display uses the variant/identity;
/// the standard Error implementation provides no chained source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabEntriesError {
    /// A later entry repeats an identity already encountered in the input order.
    DuplicateId(TabId),

    /// An icon-bearing display has no supplied icon.
    MissingIcon(TabId),

    /// A dirty entry has no description, or only whitespace after trimming.
    MissingDirtyDescription(TabId),
}

impl std::fmt::Display for TabEntriesError {
    /// Formats the typed refusal and its tab identity without changing entry state.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid tab entries: {self:?}")
    }
}

impl std::error::Error for TabEntriesError {}

/// Checked, replace-only owned snapshot with read-only entry access.
/// Empty/default collections are valid. Clone preserves the admitted data;
/// mutations require preparing another snapshot through [`Self::try_new`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TabEntries(Vec<TabEntry>);

impl TabEntries {
    /// Consumes and validates the whole entry vector before live projection.
    /// In input order, each entry is checked for duplicate identity, missing required
    /// icon, then a dirty flag without nonblank description. The first refusal is
    /// returned; the consumed vector is not returned with it. An empty vector succeeds.
    pub fn try_new(entries: Vec<TabEntry>) -> Result<Self, TabEntriesError> {
        let mut ids = std::collections::HashSet::with_capacity(entries.len());
        for entry in &entries {
            // Admit each unique identity before checking its presentation obligations.
            if !ids.insert(entry.id) {
                return Err(TabEntriesError::DuplicateId(entry.id));
            }

            // Icon-bearing entries require a concrete icon independently of identity admission.
            if entry.display != TabDisplay::Text && entry.icon.is_none() {
                return Err(TabEntriesError::MissingIcon(entry.id));
            }

            // Passive dirty meaning needs explicit nonblank text.
            if entry.dirty && entry.description.as_deref().is_none_or(|description| description.trim().is_empty()) {
                return Err(TabEntriesError::MissingDirtyDescription(entry.id));
            }
        }

        Ok(Self(entries))
    }

    /// Borrows the validated snapshot without permitting mutation that bypasses admission.
    pub fn entries(&self) -> &[TabEntry] {
        &self.0
    }
}

/// Borrowed retained label, description and dirty metadata for one offered identity.
/// This observation does not publish an accessibility tree or deliver platform narration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabItemSemantics<'a> {
    /// Retained identifying caption, including when only an icon is painted.
    pub label: &'a str,

    /// Borrowed explicit description supplied by the application, if any.
    pub description: Option<&'a str>,

    /// Passive dirty flag projected by the application.
    pub dirty: bool,
}

/// One mouse candidate in the current offered identity order; entry projection cancels incompatible order changes.
#[derive(Clone, Copy, PartialEq)]
struct ReorderPress {
    /// Original mouse identity whose capture owns subsequent events.
    pointer: PointerId,

    /// Stable identity of the eligible primary region that armed the candidate.
    source: TabId,

    /// Whether the qualified DragStart has promoted the press into a preview.
    dragging: bool,

    /// Local retirement marker; a later release cannot emit or select through it.
    cancelled: bool,

    /// Outer None means no changed insertion; inner None means append at the end.
    destination: Option<Option<TabId>>,

    /// Content-space horizontal press distance from the source cell's leading edge.
    grip: f32,

    /// Latest content-space pointer x used by the passive lifted face.
    current_x: f32,
}

/// One current entry's paint-only neighbor motion, sampled/retargeted through the existing Timeline.
struct ReorderSlide {
    /// Entry identity qualifying this presentation sample against the current projection.
    id: TabId,

    /// Latest sampled logical horizontal displacement.
    value: f32,

    /// Current insertion-gap displacement without changing canonical layout.
    target: f32,

    /// Optional existing Timeline transition, retired by owner cleanup.
    handle: Option<TransitionHandle>,

    /// Whether ordinary Update must replace/settle the current transition.
    retarget: bool,
}

/// Retained selector with caller-owned active/content state and optional document reorder.
///
/// The default strip emits only selection intents; reselecting the projected active
/// identity is a no-op. A separately authored horizontal composed mouse role emits
/// [`TabReorderRequest`] without applying it. The application owns validation and
/// the next projection. Close controls remain ordinary separately mounted children
/// of the admitted composition, never document content or a generic child slot.
///
/// Setters do not automatically request layout/paint, transfer framework Focus or
/// reveal a target. Mounted callers retain the ordinary projection/invalidation
/// owner; composed topology changes belong to that composition's checked API.
pub struct TabBar {
    /// Stable retained identity for this strip instance.
    id: WidgetInternalId,

    /// Shared latest-only selection output, consumed by the application.
    sink: TabBarSink,

    /// Separate optional reorder output, effective only in the authored composed role.
    reorder_sink: Option<TabReorderSink>,

    /// At most one captured mouse candidate/drag with stable source identity.
    reorder: Option<ReorderPress>,

    /// Bounded per-entry presentation samples for the current reorder preview.
    reorder_slides: Vec<ReorderSlide>,

    /// Retired handles retained until this owner's ordinary Update can release them.
    reorder_retired: Vec<TransitionHandle>,

    /// Owned checked entry projection; order and document meaning remain caller-owned.
    tabs: Vec<TabEntry>,

    /// Configured primary layout/navigation axis.
    axis: Axis,

    /// Whether the existing composition installed Close roles and owns the viewport.
    composed: bool,

    /// Declared direct Close control nodes paired with offered tab identities.
    close_roles: Vec<(TabId, NodeId)>,

    /// Canonical content-space selection rectangles excluding measured Close suffixes.
    primary_rects: Vec<RectF>,

    /// Standalone vertical logical offset; composed Layout clears local offsets.
    scroll_y: f32,

    /// Exact externally projected active identity, independent of the roving target.
    active_tab: Option<TabId>,

    /// Current internal roving ordinal, or usize::MAX when no target is eligible.
    focus_index: usize,

    /// Local input/Focus eligibility flag; pending reorder cleanup still has its owner.
    disabled: bool,

    /// Canonical content-space cell geometry from the most recent Layout.
    tab_rects: Vec<RectF>,

    /// Current horizontal shared-surface contact supplied by its existing owner.
    surface_contact: RefCell<Option<TabsContact>>,

    /// Local horizontal logical offset, clamped by standalone horizontal Layout.
    scroll_x: f32,

    /// Cached primary-axis content extent, despite the historical width name.
    content_width: f32,

    /// Cached allocated primary-axis extent for standalone overflow.
    viewport_width: f32,

    /// Latest primary-region hover ordinal; visual only, cleared on hover leave.
    hovered_index: Option<usize>,
}

impl TabBar {
    /// Creates an empty, enabled horizontal strip using the supplied selection slot.
    /// Active identity starts None, roving ordinal starts zero and local offsets are
    /// zero. No reorder role is configured. An existing value in the supplied slot
    /// is retained; construction emits nothing and owns no document/content.
    pub fn new(sink: TabBarSink) -> Self {
        Self {
            id: WidgetInternalId::new(),
            sink,
            reorder_sink: None,
            reorder: None,
            reorder_slides: Vec::new(),
            reorder_retired: Vec::new(),
            tabs: Vec::new(),
            axis: Axis::Horizontal,
            composed: false,
            close_roles: Vec::new(),
            primary_rects: Vec::new(),
            scroll_y: 0.0,
            active_tab: None,
            focus_index: 0,
            disabled: false,
            tab_rects: Vec::new(),
            surface_contact: RefCell::new(None),
            scroll_x: 0.0,
            content_width: 0.0,
            viewport_width: 0.0,
            hovered_index: None,
        }
    }

    /// Stores the construction-time layout/navigation axis; Horizontal is the default.
    /// This creates neither a DocumentTabs composition nor Close controls.
    pub fn with_axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Authors the separate HAL420 mouse-reorder output for a composed horizontal strip.
    /// The sink alone does not install that composition or enable vertical/touch/pen
    /// reorder. Other roles retain their ordinary selection timing.
    pub fn with_reorder_sink(mut self, sink: TabReorderSink) -> Self {
        self.reorder_sink = Some(sink);
        self
    }

    /// Checks the explicit composed-horizontal role and presence of its separate sink.
    fn reorder_authored(&self) -> bool {
        self.composed && self.axis == Axis::Horizontal && self.reorder_sink.is_some()
    }

    /// Retires candidate eligibility locally without transferring pointer-capture ownership.
    fn cancel_reorder(&mut self) {
        if let Some(press) = &mut self.reorder {
            press.cancelled = true;
            press.destination = None;
        }
    }

    /// Reports local passive-preview eligibility; framework capture/lifetime remains qualified by its owners.
    pub(crate) fn reorder_preview_active(&self) -> bool {
        self.reorder_authored() && !self.disabled && self.reorder.is_some_and(|press| press.dragging && !press.cancelled)
    }

    /// Returns a current entry's paint translation: captured source position or its identity-matched slide.
    fn reorder_offset(&self, index: usize) -> f32 {
        if !self.reorder_preview_active() {
            return 0.0;
        }

        let press = self.reorder.unwrap();
        if self.tabs[index].id == press.source {
            let cell = self.tab_rects[index];
            press.current_x - cell.x - press.grip.clamp(0.0, cell.width)
        } else {
            self.reorder_slides
                .get(index)
                .filter(|slide| slide.id == self.tabs[index].id)
                .map_or(0.0, |slide| slide.value)
        }
    }

    /// Resolves a declared Close's finite preview translation and lifted-source flag.
    /// The engine retains concrete mount, fragment and hit-sidecar qualification.
    pub(crate) fn reorder_close_pose(&self, child: NodeId) -> Option<(f32, bool)> {
        if !self.reorder_preview_active() {
            return None;
        }

        let id = self.close_roles.iter().find(|(_, node)| *node == child)?.0;
        let index = self.tabs.iter().position(|tab| tab.id == id)?;
        let offset = self.reorder_offset(index);

        offset.is_finite().then_some((offset, id == self.reorder.unwrap().source))
    }

    /// Retargets current neighbors around the eligible insertion gap without changing model/layout order.
    fn update_reorder_targets(&mut self) {
        if !self.reorder_preview_active() {
            return;
        }

        let press = self.reorder.unwrap();
        let Some(source) = self.tabs.iter().position(|tab| tab.id == press.source) else {
            return;
        };

        // The current source also needs its canonical cell geometry.
        let Some(cell) = self.tab_rects.get(source) else { return };
        let destination = press
            .destination
            .map(|before| before.and_then(|id| self.tabs.iter().position(|tab| tab.id == id)).unwrap_or(self.tabs.len()));

        for (index, slide) in self.reorder_slides.iter_mut().enumerate() {
            let target = match destination {
                Some(destination) if index > source && index < destination => -cell.width,
                Some(destination) if index < source && index >= destination => cell.width,
                _ => 0.0,
            };

            if slide.target != target {
                slide.target = target;
                slide.retarget = true;
            }
        }
    }

    /// Cancels current slide handles where possible and retains their ordinary-Update cleanup custody.
    fn retire_reorder_animations(&mut self, cx: &mut EventContext) {
        for slide in std::mem::take(&mut self.reorder_slides) {
            if let Some(handle) = slide.handle {
                cx.cancel_animation(handle);
                self.reorder_retired.push(handle);
            }
        }
    }

    /// Retires slide presentation, drops the candidate and invalidates the existing preview sidecars.
    fn clear_reorder_with_context(&mut self, cx: &mut EventContext) {
        self.retire_reorder_animations(cx);
        self.reorder = None;
        cx.invalidate_document_tab_preview();
    }

    /// Resolves a currently visible changed insertion boundary for an enabled source.
    /// Outer None rejects off-strip/missing/no-op moves; inner None denotes append.
    fn reorder_destination(&self, cx: &EventContext, local: (f32, f32), source: TabId) -> Option<Option<TabId>> {
        if !cx.tab_strip_visible_at(local) {
            return None;
        }

        let source_index = self.tabs.iter().position(|tab| tab.id == source && tab.enabled)?;
        let x = local.0 + self.scroll_x;
        let before = self
            .tabs
            .iter()
            .zip(&self.tab_rects)
            .find(|(tab, rect)| tab.id != source && x < rect.center().x)
            .map(|(tab, _)| tab.id);

        if before == self.tabs.get(source_index + 1).map(|tab| tab.id) { None } else { Some(before) }
    }

    /// Copies the configured strip axis without querying or changing its viewport.
    pub fn axis(&self) -> Axis {
        self.axis
    }

    /// Borrows the currently projected checked entries in their offered order.
    pub fn entries(&self) -> &[TabEntry] {
        &self.tabs
    }

    /// Borrows label, description and dirty state for a matching offered identity.
    /// An absent identity returns None; this performs no platform accessibility delivery.
    pub fn item_semantics(&self, id: TabId) -> Option<TabItemSemantics<'_>> {
        let entry = self.tabs.iter().find(|entry| entry.id == id)?;

        Some(TabItemSemantics {
            label:       &entry.label,
            description: entry.description.as_deref(),
            dirty:       entry.dirty,
        })
    }

    /// Returns the enabled entry at the current internal roving index, if one exists.
    /// This is independent of the active identity and does not transfer framework Focus.
    pub fn roving_target(&self) -> Option<TabId> {
        self.tabs.get(self.focus_index).filter(|entry| entry.enabled).map(|entry| entry.id)
    }

    /// Replaces the checked projection and reconciles the internal target silently.
    ///
    /// An eligible former target is retained by identity. Otherwise search forward
    /// from its former ordinal, then backward; with no former target use the first
    /// enabled entry. No eligible entry means no target. Hover is cleared; changed
    /// identity order or an unavailable dragged source cancels a current reorder.
    /// This does not select, move framework Focus, reveal or request invalidation.
    pub fn set_entries(&mut self, entries: TabEntries) {
        if !self.tabs.iter().map(|tab| tab.id).eq(entries.0.iter().map(|tab| tab.id))
            || self
                .reorder
                .is_some_and(|press| !entries.0.iter().any(|tab| tab.id == press.source && tab.enabled))
        {
            self.cancel_reorder();
        }

        let previous = self.roving_target();
        let ordinal = self.focus_index.min(entries.0.len());
        let next = if let Some(id) = previous {
            entries
                .0
                .iter()
                .position(|entry| entry.id == id && entry.enabled)
                .or_else(|| entries.0.iter().enumerate().skip(ordinal).find(|(_, entry)| entry.enabled).map(|(i, _)| i))
                .or_else(|| {
                    entries
                        .0
                        .iter()
                        .enumerate()
                        .take(ordinal)
                        .rev()
                        .find(|(_, entry)| entry.enabled)
                        .map(|(i, _)| i)
                })
        } else {
            entries.0.iter().position(|entry| entry.enabled)
        };

        self.focus_index = next.unwrap_or(usize::MAX);
        self.tabs = entries.0;
        self.hovered_index = None;
    }

    /// Replaces legacy tuple data through the same checked text-entry path.
    /// Duplicate identities silently refuse the whole update, preserving the old strip.
    /// Use [`TabEntries::try_new`] for a typed refusal. The configured axis is unchanged.
    pub fn set_tabs(&mut self, tabs: &[(TabId, &str, bool)]) {
        let entries = tabs
            .iter()
            .map(|&(id, label, enabled)| {
                let mut entry = TabEntry::new(id, label);
                entry.enabled = enabled;
                entry
            })
            .collect();

        if let Ok(entries) = TabEntries::try_new(entries) {
            self.set_entries(entries);
        }
    }

    /// Stores the exact externally owned active option without membership validation.
    /// No selection output, roving change, reveal or invalidation is requested.
    pub fn set_active_tab(&mut self, tab_id: Option<TabId>) {
        self.active_tab = tab_id;
    }

    /// Returns the standalone horizontal logical offset, not an ancestor viewport position.
    /// A composed strip clears local offsets during Layout and uses its ScrollArea.
    pub fn scroll_x(&self) -> f32 {
        self.scroll_x
    }

    /// Stores the supplied local horizontal logical offset without validation.
    /// Standalone horizontal Layout clamps it to the current scroll range. Composed
    /// Layout resets both offsets; vertical Layout manages its separate vertical offset.
    /// This setter does not request layout/paint or scroll an ancestor.
    pub fn set_scroll_x(&mut self, scroll_x: f32) {
        self.scroll_x = scroll_x;
    }

    /// Stores local disabledness and marks an existing reorder canceled when disabling.
    /// This does not independently settle framework Focus/Capture or request invalidation;
    /// current interaction cleanup remains with the existing input/lifecycle owners.
    pub fn set_disabled(&mut self, disabled: bool) {
        if disabled {
            self.cancel_reorder();
        }
        self.disabled = disabled;
    }

    /// Publishes an eligible nonactive identity to the latest-only selection slot.
    /// The projected active identity is unchanged; disabled, missing and reselected targets are inert.
    fn activate_tab(&mut self, index: usize) -> bool {
        if self.disabled {
            return false;
        }

        if let Some(entry) = self.tabs.get(index) {
            // SPEC-HAL-219 INV-E1 and INV-C3 suppress selection for disabled or already active tabs.
            if !entry.enabled {
                return false; // INV-E1: disabled tab is inert
            }

            // INV-C3: The externally projected active identity must not be re-emitted.
            if self.active_tab == Some(entry.id) {
                return false;
            }

            self.sink.set(Some(entry.id));

            return true;
        }

        false
    }

    /// Moves the internal roving index without wrapping or selecting, skipping disabled entries.
    /// Standalone reveal uses the last layout; composed reveal is requested separately.
    fn move_focus(&mut self, delta: isize) {
        if self.tabs.is_empty() {
            return;
        }

        let mut candidate = self.focus_index;
        for _ in 0..self.tabs.len() {
            let Some(next) = candidate.checked_add_signed(delta) else {
                break;
            };

            // A checked ordinal must also name an offered entry.
            let Some(entry) = self.tabs.get(next) else {
                break;
            };

            // Only eligible offered entries can become the internal roving target.
            if entry.enabled {
                self.focus_index = next;
                break;
            }
            candidate = next;
        }

        self.ensure_index_visible(self.focus_index);
    }

    /// Reveals a cached cell through standalone axis-local overflow and clamps its offset.
    /// Composed strips leave this operation to the existing ancestor viewport.
    fn ensure_index_visible(&mut self, index: usize) {
        if self.composed {
            return;
        }

        if let Some(r) = self.tab_rects.get(index).copied() {
            let vw = self.viewport_width;
            let (start, extent) = if self.axis == Axis::Horizontal { (r.x, r.width) } else { (r.y, r.height) };
            let offset = if self.axis == Axis::Horizontal { &mut self.scroll_x } else { &mut self.scroll_y };
            if start < *offset {
                *offset = start;
            } else if start + extent > *offset + vw {
                *offset = start + extent - vw;
            }

            let max_scroll = (self.content_width - vw).max(0.0);
            *offset = offset.clamp(0.0, max_scroll);
        }
    }

    /// Installs the composition's declared direct Close roles and clears local offsets.
    /// This private seam does not create generic children or own document content.
    pub(crate) fn set_close_roles(&mut self, roles: Vec<(TabId, NodeId)>) {
        self.composed = true;
        self.close_roles = roles;
        self.scroll_x = 0.0;
        self.scroll_y = 0.0;
    }

    /// Resolves the current enabled identity's cached primary rectangle, excluding its Close suffix.
    pub(crate) fn primary_rect(&self, id: TabId) -> Option<RectF> {
        let index = self.tabs.iter().position(|entry| entry.id == id && entry.enabled)?;
        self.primary_rects.get(index).copied()
    }

    /// Reports whether the existing composition supplied this strip's Close-role topology.
    pub(crate) fn is_composed(&self) -> bool {
        self.composed
    }

    /// Reports local navigation eligibility without changing framework Focus.
    pub(crate) fn navigation_enabled(&self) -> bool {
        !self.disabled
    }

    /// Invalidates the local cue and requests eligible composed reveal through the existing deferred owner.
    fn note_roving(&self, cx: &mut EventContext) {
        cx.invalidate_paint();

        if self.composed {
            if let Some(id) = self.roving_target() {
                cx.request_tab_strip_reveal(id);
            }
        }
    }
}

impl WidgetDowncast for TabBar {
    /// Exposes this strip for immutable concrete-type inspection.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Exposes this strip for a scoped mutable downcast.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl TabBar {
    /// Replaces the current shared-surface contact and reports whether its value changed.
    pub(crate) fn set_surface_contact(&self, contact: Option<TabsContact>) -> bool {
        if *self.surface_contact.borrow() == contact {
            false
        } else {
            *self.surface_contact.borrow_mut() = contact;
            true
        }
    }

    /// Derives the existing snapped face from canonical geometry and local offsets.
    fn mechanical_face(&self, index: usize, rect: RectF, scale: f32) -> RectF {
        let tab = self.tab_rects[index];
        let abs = RectF::new(rect.x + tab.x - self.scroll_x, rect.y + tab.y - self.scroll_y, tab.width, tab.height);
        if self.axis == Axis::Vertical {
            let left = snap_to_physical(abs.x, scale);
            let right = snap_to_physical(abs.right(), scale) - 1.0 / scale;
            let top = snap_to_physical(abs.y, scale);
            let bottom = snap_to_physical(abs.bottom(), scale);
            return RectF::new(left, top, (right - left).max(0.0), bottom - top);
        }

        let inset = if abs.width.min(abs.height) > 2.0 { 1.0 } else { 0.0 };
        let left = snap_to_physical(abs.x, scale);
        let boundary = self.tab_rects.get(index + 1).map_or(abs.right(), |next| rect.x + next.x - self.scroll_x);
        let right = snap_to_physical(boundary, scale);
        let top = snap_to_physical(abs.y + inset, scale);

        RectF::new(left, top, right - left, snap_to_physical(rect.bottom(), scale) - 1.0 / scale - top)
    }

    /// Selects ordinary or mechanical face geometry without mutating layout or applying ancestor scroll twice.
    fn displayed_face(&self, index: usize, rect: RectF, scale: f32, mechanical: bool) -> RectF {
        if mechanical {
            self.mechanical_face(index, rect, scale)
        } else {
            let tab = self.tab_rects[index];
            RectF::new(rect.x + tab.x - self.scroll_x, rect.y + tab.y - self.scroll_y, tab.width, tab.height)
        }
    }

    /// Paints one current entry's face, caption/icon, passive dirty mark and independent focus cue.
    fn paint_entry(&self, cx: &mut PaintContext, rect: RectF, i: usize, layer: u32, recipe: Option<&TabBarRecipe>, contact: Option<&TabsContact>) {
        let font_size = cx.theme.typography.font_size;
        let controls = &cx.theme.colors.controls;
        let mechanical = recipe.is_some();
        let stroke = cx.theme.focus_ring.focused_width;
        let scroll = contact.map_or((0.0, 0.0), |contact| contact.scroll);
        let entry = &self.tabs[i];
        let TabEntry { id, label, enabled, .. } = entry;
        let abs_rect = self.displayed_face(i, rect, cx.scale_factor, false);
        let primary = self.primary_rects[i].translate(rect.x - self.scroll_x, rect.y - self.scroll_y);

        // Current keyboard ownership is distinct from selected content.
        let focused = !self.disabled
            && *enabled
            && i == self.focus_index
            && cx.has_focus_cue()
            && stroke > 0.0
            && stroke.is_finite()
            && abs_rect.x.is_finite()
            && abs_rect.y.is_finite()
            && abs_rect.width > 0.0
            && abs_rect.width.is_finite()
            && abs_rect.height > 0.0
            && abs_rect.height.is_finite();

        // Background
        let is_active = self.active_tab == Some(*id);
        let is_hovered = self.hovered_index == Some(i) && *enabled && ((!mechanical && self.axis == Axis::Horizontal) || !self.disabled);
        let surface = recipe.map(|recipe| {
            let ordinary = if is_active {
                &recipe.selected
            } else if is_hovered {
                &recipe.hovered
            } else {
                &recipe.inactive
            };
            if self.disabled || !*enabled { recipe.disabled.as_ref().unwrap_or(ordinary) } else { ordinary }
        });
        let face = if self.axis == Axis::Vertical {
            let face = self.displayed_face(i, rect, cx.scale_factor, true);
            if let Some((recipe, surface)) = recipe.zip(surface) {
                paint_vertical_tab_face(cx, face, recipe, is_active, surface, i == 0, i + 1 == self.tabs.len());
            } else {
                let bg = if is_active {
                    controls.background_pressed
                } else if is_hovered {
                    controls.background_hover
                } else {
                    controls.background
                };
                let edge = snap_to_physical(cx.theme.borders.b1.max(0.0), cx.scale_factor)
                    .min(face.width * 0.5)
                    .min(face.height * 0.5);
                cx.scene.push_rect(face, cx.theme.colors.borders.default, layer, None);
                let inner = RectF::new(face.x + edge, face.y + edge, face.width - edge, face.height - edge - if i + 1 == self.tabs.len() { edge } else { 0.0 });
                cx.scene.push_rect(inner, bg, layer + 1, None);
                cx.scene
                    .push_rect(RectF::new(face.right(), face.y, cx.one_px(), face.height), cx.theme.colors.borders.default, layer, None);
            }
            Some(face)
        } else if let Some((recipe, surface)) = recipe.zip(surface) {
            let face = self
                .displayed_face(i, rect.translate(-scroll.0, -scroll.1), cx.scale_factor, true)
                .translate(scroll.0, scroll.1);
            let active_neighbor_on_right = self.active_tab.filter(|_| !is_active && !self.reorder_preview_active()).and_then(|active| {
                if self.tabs.get(i + 1).is_some_and(|tab| tab.id == active) {
                    Some(true)
                } else if i > 0 && self.tabs[i - 1].id == active {
                    Some(false)
                } else {
                    None
                }
            });
            paint_tab_face(cx, face, recipe, is_active, surface, active_neighbor_on_right, contact, layer);
            Some(face)
        } else {
            let attached = contact.filter(|c| is_active && c.joined.iter().next().is_some());
            let bg = if let Some(attached) = attached {
                attached.fill
            } else if is_active {
                controls.background_pressed
            } else if is_hovered {
                controls.background_hover
            } else {
                controls.background
            };
            cx.scene.push_rect(abs_rect, bg, layer, None);
            if is_active {
                let indicator_height = 2.0;
                let indicator_rect = RectF::new(abs_rect.x, abs_rect.bottom() - indicator_height, abs_rect.width, indicator_height);
                let mut indicator = Rects::default();
                indicator.add(indicator_rect);
                if let Some(attached) = attached {
                    for run in attached.joined.iter() {
                        indicator.subtract(RectF::new(run.x, indicator_rect.y, run.width, indicator_rect.height));
                    }
                }
                for run in indicator.iter() {
                    cx.scene.push_rect(run, cx.theme.colors.borders.focus, layer + 1, None);
                }
            }
            None
        };

        // Text label
        let text_color = if !*enabled || ((mechanical || self.axis == Axis::Vertical) && self.disabled) {
            cx.theme.colors.typography.muted
        } else if mechanical {
            cx.theme.colors.typography.primary
        } else {
            controls.text
        };
        let font = if is_active && *enabled {
            cx.theme.ui_text(font_size, crate::platform::font_manager::DesktopFont::SemiBold)
        } else {
            cx.theme.ui_body(font_size)
        };
        let run = font.shape(cx.text_engine, label);
        let gap = cx.theme.tab_padding_x() * 0.5;
        let text_width = if entry.display == TabDisplay::Icon { 0.0 } else { run.width };
        let icon_width = if entry.display == TabDisplay::Text {
            0.0
        } else {
            font_size + if text_width > 0.0 { gap } else { 0.0 }
        };
        let dirty_width = if entry.dirty { font_size * 0.5 + gap } else { 0.0 };
        let content_width = text_width + icon_width + dirty_width;
        let start = if self.axis == Axis::Vertical && entry.display != TabDisplay::Icon {
            primary.x + cx.theme.tab_padding_x()
        } else {
            primary.x + (primary.width - content_width) * 0.5
        };
        let text_y = primary.y + (primary.height - run.height) * 0.5;
        let text_x = start + icon_width;
        let content_layer = layer + if mechanical { 6 } else { 1 };

        // Display controls icon/text emission; dirty is a separate passive mark.
        if entry.display != TabDisplay::Text {
            if let Some(glyph) = entry.icon.and_then(|icon| cx.icon_registry.get(icon)) {
                cx.scene
                    .push_icon(glyph, start, primary.center().y - font_size * 0.5, font_size, text_color, content_layer);
            }
        }

        if entry.display != TabDisplay::Icon {
            cx.scene
                .push_text_with_backgrounds(&run, text_x, text_y, text_color, vec![], content_layer, None);
        }

        if entry.dirty {
            let diameter = (font_size * 0.3).max(cx.one_px());
            cx.scene.push_rounded_rect(
                RectF::new(start + content_width - font_size * 0.5, primary.center().y - diameter * 0.5, diameter, diameter),
                text_color,
                RoundedCorners::uniform(diameter * 0.5),
                content_layer,
                None,
            );
        }

        if focused {
            if let Some(face) = face {
                let caption = RectF::new(start, text_y, content_width, run.height);
                let mut focus_face = if self.composed { face.intersection(&primary).unwrap_or_default() } else { face };
                let pixel = cx.one_px();
                let selected_rule = snap_to_physical(2.0, cx.scale_factor).max(pixel);
                if mechanical && is_active && cx.theme.is_dark() && self.axis == Axis::Vertical {
                    // Keep the focus perimeter and its fallback mark off the leading rule.
                    let inset = selected_rule.min(focus_face.width);
                    focus_face.x += inset;
                    focus_face.width -= inset;
                }
                let desktop_cue = (mechanical && cx.theme.is_dark() && cx.theme.ordinary_control_focus()).then(|| {
                    // SPEC-HAL-012 INV-012-DESKTOP-STATE. Reserve the shared
                    // rail, selection stripe and actual shaped caption.
                    let top = if is_active && self.axis == Axis::Horizontal { selected_rule } else { pixel };
                    let cue = RectF::new(focus_face.x + pixel, focus_face.y + top, focus_face.width - 2.0 * pixel, focus_face.height - top - pixel);
                    let clearance = (caption.x - cue.x)
                        .min(cue.right() - caption.right())
                        .min(caption.y - cue.y)
                        .min(cue.bottom() - caption.bottom());
                    (cue, clearance)
                });
                if let Some((cue, clearance)) = desktop_cue.filter(|(_, clearance)| *clearance >= cx.one_px()) {
                    cx.paint_control_focus(cue, 1.0, clearance, cx.has_capture(), layer + 7);
                } else if let Some((mark, corners)) = tab_focus_mark(focus_face, rect, caption, abs_rect.center().y, stroke, cx.scale_factor) {
                    // The small mark keeps the original active perimeter distinct.
                    let ink = if mechanical { cx.theme.tab_focus_color() } else { cx.theme.colors.borders.focus };
                    cx.scene.push_rounded_rect(mark, ink, corners, layer + 7, None);
                }
            } else {
                cx.scene
                    .push_border_rect(abs_rect, cx.theme.colors.borders.focus, stroke, if layer == LAYER_CONTENT { LAYER_FOCUS } else { layer + 7 }, None);
            }
        }
    }

    /// Offers the current horizontal active face's contact span when no reorder preview is active.
    pub(crate) fn selected_contact_span(&self, rect: RectF, scale: f32, mechanical: bool) -> Option<RectF> {
        if self.axis != Axis::Horizontal || self.reorder_preview_active() {
            return None;
        }

        let index = self.tabs.iter().position(|tab| Some(tab.id) == self.active_tab)?;
        let face = self.displayed_face(index, rect, scale, mechanical);
        let pixel = 1.0 / scale;
        let inset = if mechanical { pixel } else { 0.0 };
        let y = if mechanical { face.bottom() } else { face.bottom() - pixel };

        (face.width > 2.0 * inset && face.height > 0.0).then(|| RectF::new(face.x + inset, y, face.width - 2.0 * inset, pixel))
    }
}

impl Widget for TabBar {
    fn theme_change_requires_layout(&self, previous: &crate::core::theme::Theme, next: &crate::core::theme::Theme) -> bool {
        let metrics = |theme: &crate::core::theme::Theme| {
            (
                theme.ui_body(theme.typography.font_size),
                theme.tab_padding_x(),
                theme.tab_height(),
                theme.spacing.xxs,
                !theme.is_dark() && theme.ordinary_tab_bar(),
            )
        };
        metrics(previous) != metrics(next)
    }

    /// Releases retired handles and settles/retargets current neighbor slides with the existing Timeline.
    /// Preview motion uses the existing 0.22-second EaseOut; it never reorders entries.
    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        for handle in self.reorder_retired.drain(..) {
            cx.cancel_animation(handle);
        }

        if !self.reorder_preview_active() {
            for slide in std::mem::take(&mut self.reorder_slides) {
                if let Some(handle) = slide.handle {
                    cx.cancel_animation(handle);
                }
            }

            return;
        }

        self.update_reorder_targets();
        let mut changed = false;
        for slide in &mut self.reorder_slides {
            let current = slide
                .handle
                .and_then(|handle| cx.sample_animation::<f32>(handle).and_then(|sample| sample.into_value()))
                .unwrap_or(slide.value);

            if slide.retarget {
                if let Some(handle) = slide.handle.take() {
                    cx.cancel_animation(handle);
                }

                slide.handle = (current != slide.target)
                    .then(|| {
                        cx.start_animation(Animation {
                            from:     current,
                            to:       slide.target,
                            duration: 0.22,
                            easing:   Easing::EaseOut,
                        })
                    })
                    .flatten();
                slide.retarget = false;
            }

            let value = if slide.handle.is_some_and(|handle| cx.animation_is_active(handle)) {
                current
            } else {
                if let Some(handle) = slide.handle.take() {
                    cx.cancel_animation(handle);
                }
                slide.target
            };
            changed |= slide.value != value;
            slide.value = value;
        }

        if changed {
            cx.invalidate_paint();
        }
    }

    /// Reports pending retired-handle cleanup, active slide handles or requested retargets.
    fn needs_update(&self) -> bool {
        !self.reorder_retired.is_empty() || self.reorder_slides.iter().any(|slide| slide.handle.is_some() || slide.retarget)
    }

    /// Uses the same ordinary work predicate so motion and handle retirement can settle.
    fn needs_animation(&self) -> bool {
        self.needs_update()
    }

    /// Measures current entries and actual declared Close children, reserving disjoint primary/suffix rectangles.
    /// Publishes canonical geometry and axis-sensitive extent; composed strips clear local
    /// offsets so the ancestor viewport remains the scroll/clip/reveal owner.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let font_size = cx.theme.typography.font_size;
        let padding_x = cx.theme.tab_padding_x();
        let mut height = cx.theme.tab_height();
        let medium = TextStyle {
            font_size,
            weight: FontWeight::Medium,
            ..TextStyle::default()
        };
        let body = cx.theme.ui_body(font_size);
        let active = cx.theme.ui_text(font_size, crate::platform::font_manager::DesktopFont::SemiBold);
        let light_style = (!cx.theme.is_dark() && cx.theme.ordinary_tab_bar()).then_some(medium);

        self.tab_rects.clear();
        self.primary_rects.clear();
        let mut cursor = 0.0f32;
        let mut cross_width = 0.0f32;

        for entry in &self.tabs {
            let run = body.shape(cx.text_engine, &entry.label);
            // Reserve both genuine weights before selection changes.
            let (width, text_height) = if active.font.is_some() || light_style.is_some() {
                active
                    .shape_styled(cx.text_engine, &entry.label, light_style.as_ref())
                    .map_or((run.width, run.height), |selected| (run.width.max(selected.width), run.height.max(selected.height)))
            } else {
                (run.width, run.height)
            };
            let text_width = if entry.display == TabDisplay::Icon { 0.0 } else { width };
            let icon_width = if entry.display == TabDisplay::Text {
                0.0
            } else {
                font_size + if text_width > 0.0 { padding_x * 0.5 } else { 0.0 }
            };
            let dirty_width = if entry.dirty { font_size * 0.5 + padding_x * 0.5 } else { 0.0 };
            let primary_width = text_width + icon_width + dirty_width + padding_x * 2.0;
            let close = self.close_roles.iter().find(|(id, _)| *id == entry.id).map(|(_, node)| *node);
            let close_size = close.map_or(Size::zero(), |node| {
                assert!(children.contains(&node), "HAL420: composed Close is a direct child");
                cx.layout_child(node, Constraints::unbounded())
            });
            let caption_height = match entry.display {
                TabDisplay::Text => text_height,
                TabDisplay::Icon => font_size,
                TabDisplay::TextAndIcon => text_height.max(font_size),
            };
            let minimum = if cx.theme.measured_desktop() { height.max(caption_height + 2.0) } else { height };
            let cell_height = minimum.max(close_size.height);
            height = height.max(cell_height);
            let gutter = if close.is_some() { cx.theme.spacing.xxs } else { 0.0 };
            let width = primary_width + close_size.width + gutter;
            let (x, y) = if self.axis == Axis::Horizontal { (cursor, 0.0) } else { (0.0, cursor) };
            self.tab_rects.push(RectF::new(x, y, width, cell_height));
            self.primary_rects.push(RectF::new(x, y, primary_width, cell_height));
            cross_width = cross_width.max(width);
            cursor += if self.axis == Axis::Horizontal { width } else { cell_height };
        }

        let natural = if self.axis == Axis::Horizontal {
            Size::new(cursor, height)
        } else {
            Size::new(cross_width, cursor)
        };
        let size = if self.composed || self.axis == Axis::Vertical {
            constraints.constrain(natural)
        } else {
            Size::new(natural.width.min(constraints.max_width), natural.height.min(constraints.max_height))
        };
        let allocated_cross = cross_width.max(size.width);
        for (index, entry) in self.tabs.iter().enumerate() {
            let cell = &mut self.tab_rects[index];
            let primary = &mut self.primary_rects[index];
            // Canonical row/column geometry precedes placement of the real Close control.
            if self.axis == Axis::Horizontal {
                cell.height = height;
                primary.height = height;
            } else {
                primary.width += allocated_cross - cell.width;
                cell.width = allocated_cross;
            }

            if let Some((_, child)) = self.close_roles.iter().find(|(id, _)| *id == entry.id) {
                let size = cx.layout_child(*child, Constraints::unbounded());
                cx.set_child_rect(*child, RectF::new(primary.right(), cell.y + (cell.height - size.height) * 0.5, size.width, size.height));
            }
        }

        self.content_width = cursor;
        self.update_reorder_targets();
        self.viewport_width = if self.axis == Axis::Horizontal { size.width } else { size.height };
        if self.composed {
            self.scroll_x = 0.0;
            self.scroll_y = 0.0;
        } else {
            let offset = if self.axis == Axis::Horizontal { &mut self.scroll_x } else { &mut self.scroll_y };
            *offset = offset.clamp(0.0, (cursor - self.viewport_width).max(0.0));
        }

        if self.composed || self.axis == Axis::Vertical {
            LayoutResult::new(size, natural)
        } else {
            LayoutResult::fit(size)
        }
    }

    /// Paints the current projection and finite passive reorder translations using canonical cached geometry.
    /// The lifted source occurs once; actual Close fragments and ancestor clipping remain engine-owned.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if self.tabs.is_empty() {
            return;
        }

        let mut recipe = cx.theme.tab_bar_recipe();
        let contact = if self.axis == Axis::Horizontal { *self.surface_contact.borrow() } else { None };
        if let (Some(recipe), Some(contact)) = (&mut recipe, contact) {
            if contact.joined.iter().next().is_some() {
                if cx.theme.is_dark() {
                    // Carry the joined fill across the flat stock face, including
                    // the upper stop (SPEC-HAL-012 INV-012-GRAPHITE-RELIEF).
                    for stop in &mut recipe.selected.face.stops {
                        stop.color = contact.fill;
                    }
                } else if let Some(stop) = recipe.selected.face.stops.last_mut() {
                    stop.color = contact.fill;
                }
            }
        }

        let mechanical = recipe.is_some();

        // Bound this strip's paint while applying its axis-local offsets.
        // The composed ancestor retains its own viewport clip and transform.
        cx.scene.begin_clip(rect, None);

        let scroll = contact.map_or((0.0, 0.0), |c| c.scroll);
        let rail_y = snap_to_physical(rect.bottom() - scroll.1, cx.scale_factor) + scroll.1 - cx.one_px();
        if let Some(recipe) = &recipe {
            cx.scene.push_gradient_rect(rect, 0.0, &recipe.rail, LAYER_CONTENT, None);
            if self.axis == Axis::Horizontal {
                let mut rail = Rects::default();
                rail.add(RectF::new(rect.x, rail_y, rect.width, cx.one_px()));
                if let Some(contact) = contact {
                    for cut in contact.rail_cuts.iter() {
                        rail.subtract(cut)
                    }
                }
                for run in rail.iter() {
                    cx.scene.push_rect(run, recipe.boundary, LAYER_CONTENT + 1, None);
                }
            } else {
                let x = snap_to_physical(rect.right(), cx.scale_factor) - cx.one_px();
                cx.scene
                    .push_rect(RectF::new(x, rect.y, cx.one_px(), rect.height), recipe.boundary, LAYER_CONTENT + 1, None);
            }
        }

        let source = self
            .reorder
            .filter(|_| self.reorder_preview_active())
            .and_then(|press| self.tabs.iter().position(|tab| tab.id == press.source));
        for i in 0..self.tabs.len() {
            if Some(i) != source {
                self.paint_entry(cx, rect.translate(self.reorder_offset(i), 0.0), i, LAYER_CONTENT, recipe.as_ref(), contact.as_ref());
            }
        }

        if let Some(source) = source {
            let moved = rect.translate(self.reorder_offset(source), 0.0);
            let face = self.displayed_face(source, moved, cx.scale_factor, mechanical);
            if !mechanical || !cx.theme.is_dark() {
                let shadow = RectF::new(face.x - 2.0, face.y + 3.0, face.width + 4.0, face.height + 2.0);
                cx.scene.push_rect(shadow, cx.theme.colors.surfaces.base0.with_alpha(0.35), 23, None);
            }
            cx.scene.push_rect(face, cx.theme.colors.surfaces.level3.with_alpha(1.0), 24, None);
            self.paint_entry(cx, moved, source, 24, recipe.as_ref(), None);
            cx.scene.push_border_rect(face, cx.theme.colors.accents.primary, cx.one_px(), 31, None);
        }

        if let Some(press) = self.reorder.filter(|press| press.dragging && !press.cancelled) {
            let pixel = cx.one_px();
            let ink = cx.theme.colors.accents.primary;
            if let Some(before) = press.destination {
                let x = match before {
                    Some(id) => self.tabs.iter().position(|tab| tab.id == id).map(|i| self.tab_rects[i].x),
                    None => self.tab_rects.last().map(|cell| cell.right()),
                };
                if let Some(mut x) = x {
                    if let Some(source) = source {
                        if before.is_none()
                            || before
                                .and_then(|id| self.tabs.iter().position(|tab| tab.id == id))
                                .is_some_and(|target| target > source)
                        {
                            x -= self.tab_rects[source].width;
                        }
                    }
                    cx.scene
                        .push_rect(RectF::new(rect.x + x - self.scroll_x, rect.y + pixel, pixel, (rect.height - 2.0 * pixel).max(0.0)), ink, 40, None);
                }
            }
        }

        cx.scene.end_clip();
    }

    /// Handles qualified Target input through the existing pointer/gesture and navigation routes.
    /// Default PrimaryDown selects; the authored composed mouse role defers selection to
    /// qualified release and can emit a separate reorder request. Close suffixes are excluded.
    /// Standalone wheel offsets and axis-owned roving keys do not select content.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        if let Event::Pointer(pe) = event {
            if let Some(mut press) = self.reorder.filter(|press| press.pointer == pe.id) {
                if self.disabled || press.cancelled || pe.pointer_type != PointerType::Mouse || !cx.has_pointer_capture() {
                    self.clear_reorder_with_context(cx);
                    cx.release_pointer();
                    cx.invalidate_paint();
                    return true;
                }

                match pe.kind {
                    PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                        self.cancel_reorder();
                        self.retire_reorder_animations(cx);
                        cx.invalidate_document_tab_preview();
                        return true;
                    }
                    PointerEventKind::DragStart => {
                        if press.dragging {
                            return true;
                        }

                        press.dragging = true;
                        press.current_x = pe.local_pos.0 + self.scroll_x;
                        press.destination = self.reorder_destination(cx, pe.local_pos, press.source);
                        self.reorder = Some(press);
                        self.reorder_slides = self
                            .tabs
                            .iter()
                            .map(|tab| ReorderSlide {
                                id:       tab.id,
                                value:    0.0,
                                target:   0.0,
                                handle:   None,
                                retarget: false,
                            })
                            .collect();
                        self.update_reorder_targets();
                        cx.request_gesture_commit();
                        cx.invalidate_document_tab_preview();
                        return true;
                    }
                    PointerEventKind::Move if press.dragging => {
                        press.current_x = pe.local_pos.0 + self.scroll_x;
                        press.destination = self.reorder_destination(cx, pe.local_pos, press.source);
                        if self.reorder != Some(press) {
                            self.reorder = Some(press);
                            self.update_reorder_targets();
                            cx.invalidate_paint();
                        }
                        return true;
                    }
                    PointerEventKind::Up if pe.button == Some(PointerButton::Primary) => {
                        self.clear_reorder_with_context(cx);
                        cx.release_pointer();

                        if press.dragging {
                            if let Some(before) = self.reorder_destination(cx, pe.local_pos, press.source) {
                                self.reorder_sink.as_ref().expect("authored reorder sink").set(Some(TabReorderRequest {
                                    dragged: press.source,
                                    before,
                                    order: self.tabs.iter().map(|tab| tab.id).collect(),
                                }));
                            }
                        } else if cx.tab_strip_visible_at(pe.local_pos) {
                            if let Some(index) = self.tabs.iter().position(|tab| tab.id == press.source && tab.enabled) {
                                let point = crate::core::math::Point::new(pe.local_pos.0 + self.scroll_x, pe.local_pos.1 + self.scroll_y);
                                let primary = self.primary_rects[index];
                                if point.x >= primary.x && point.x < primary.right() && point.y >= primary.y && point.y < primary.bottom() {
                                    self.activate_tab(index);
                                }
                            }
                        }
                        cx.invalidate_paint();
                        return true;
                    }
                    _ => {}
                }
            }
        }

        // INV-E2: Ordinary disabled input is inert after existing candidate cleanup.
        if self.disabled {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                match pe.kind {
                    // Standalone overflow uses the configured axis; horizontal wheel delta wins
                    // when present. Composed strips yield to the existing ancestor viewport.
                    PointerEventKind::Scroll { delta_x, delta_y } => {
                        if self.composed {
                            return false;
                        }

                        let max_scroll = (self.content_width - self.viewport_width).max(0.0);
                        if max_scroll > 0.0 {
                            let d = if delta_x != 0.0 { delta_x } else { delta_y };
                            let offset = if self.axis == Axis::Horizontal { &mut self.scroll_x } else { &mut self.scroll_y };
                            *offset = (*offset - d).clamp(0.0, max_scroll);
                        }
                        cx.invalidate_paint();
                        true
                    }
                    PointerEventKind::Down if pe.button == Some(PointerButton::Primary) => {
                        // Hit-test in content space: pointer-local x plus scroll offset.
                        let (lx, ly) = pe.local_pos;
                        let content_x = lx + self.scroll_x;
                        let content_y = ly + self.scroll_y;
                        for (i, tab_rect) in self.primary_rects.iter().enumerate() {
                            if content_x >= tab_rect.x
                                && content_x < tab_rect.x + tab_rect.width
                                && content_y >= tab_rect.y
                                && content_y < tab_rect.y + tab_rect.height
                            {
                                if !self.tabs[i].enabled {
                                    return true;
                                }

                                self.focus_index = i;
                                if self.reorder_authored() && pe.pointer_type == PointerType::Mouse {
                                    if self.reorder.is_none() {
                                        self.reorder = Some(ReorderPress {
                                            pointer:     pe.id,
                                            source:      self.tabs[i].id,
                                            dragging:    false,
                                            cancelled:   false,
                                            destination: None,
                                            grip:        content_x - self.tab_rects[i].x,
                                            current_x:   content_x,
                                        });
                                        cx.capture_pointer(PointerButton::Primary);
                                    }
                                    cx.invalidate_paint();
                                    return true;
                                }
                                self.activate_tab(i);
                                cx.invalidate_paint();
                                return true;
                            }
                        }
                        false
                    }
                    // Track which tab the pointer is over for hover highlight.
                    // Hit-test in content space (pointer-local x plus scroll
                    // offset), mirroring the Down arm. TabBar has no hover
                    // animation, so invalidate this owner's paint when the hovered tab
                    // changes. Not consumed: hover is visual only, so the
                    // framework's hover lifecycle still applies.
                    PointerEventKind::Move => {
                        let (lx, ly) = pe.local_pos;
                        let content_x = lx + self.scroll_x;
                        let content_y = ly + self.scroll_y;
                        let new_hover = self.primary_rects.iter().position(|tab_rect| {
                            content_x >= tab_rect.x
                                && content_x < tab_rect.x + tab_rect.width
                                && content_y >= tab_rect.y
                                && content_y < tab_rect.y + tab_rect.height
                        });
                        if new_hover != self.hovered_index {
                            self.hovered_index = new_hover;
                            cx.invalidate_paint();
                        }
                        false
                    }
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down => match ke.key_code {
                KeyCode::Left if self.axis == Axis::Horizontal => {
                    self.move_focus(-1);
                    self.note_roving(cx);
                    true
                }
                KeyCode::Right if self.axis == Axis::Horizontal => {
                    self.move_focus(1);
                    self.note_roving(cx);
                    true
                }
                KeyCode::Up if self.axis == Axis::Vertical && cx.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Navigation => {
                    self.move_focus(-1);
                    self.note_roving(cx);
                    true
                }
                KeyCode::Down if self.axis == Axis::Vertical && cx.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Navigation => {
                    self.move_focus(1);
                    self.note_roving(cx);
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Returns this strip instance's stable internal identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Declares framework Focus eligibility while the local disabled flag is false.
    fn focusable(&self) -> bool {
        !self.disabled
    }

    /// Moves the internal target to an offered, enabled active identity when one exists.
    /// Otherwise the existing roving target is retained; no selection is emitted.
    fn on_focus(&mut self, _cx: &mut EventContext) {
        if let Some(active) = self.active_tab {
            if let Some(idx) = self.tabs.iter().position(|entry| entry.id == active && entry.enabled) {
                self.focus_index = idx;
            }
        }
    }

    /// Retires a present reorder candidate and its preview without selecting or changing documents.
    fn on_blur(&mut self, cx: &mut EventContext) {
        if self.reorder.is_some() {
            self.cancel_reorder();
            self.clear_reorder_with_context(cx);
        }
    }

    /// Declares Drag only for the explicitly authored composed-horizontal role.
    /// Framework availability, pointer type and actual routing still qualify admission.
    fn gesture_surface(&self) -> &'static [GestureKind] {
        if self.reorder_authored() { &[GestureKind::Drag] } else { &[] }
    }

    /// Clears the preview only when the canceled pointer matches the current candidate.
    fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, pointer: PointerId, _: CancellationReason) {
        if self.reorder.is_some_and(|press| press.pointer == pointer) {
            self.clear_reorder_with_context(cx);
        }
    }

    /// Retires the current reorder candidate and preview on routed gesture cancellation.
    fn on_gesture_cancel(&mut self, cx: &mut EventContext, _: GestureKind) {
        self.cancel_reorder();
        self.clear_reorder_with_context(cx);
    }

    /// Clears a retained hover ordinal and invalidates paint only when that local value existed.
    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        if self.hovered_index.is_some() {
            self.hovered_index = None;
            cx.invalidate_paint();
        }
    }

    /// Allows the framework activation entry while locally enabled; the target is checked at use.
    fn accepts_keyboard_activation(&self) -> bool {
        !self.disabled
    }

    /// Publishes the current eligible nonactive target and requests frames only on successful emission.
    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        if self.disabled {
            return;
        }

        if self.activate_tab(self.focus_index) {
            cx.request_continuous_frames();
        }
    }

    /// Participates in ordinary hit testing; current primary/suffix and preview exclusions retain their owners.
    fn hit_testable(&self) -> bool {
        true
    }

    /// Declares standalone wheel interest; composed scrolling remains with the ancestor viewport.
    fn wants_scroll(&self) -> bool {
        !self.composed
    }

    /// Returns the stable diagnostic widget type name.
    fn debug_type_name(&self) -> &'static str {
        "TabBar"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            event::{FusedInputEvent, InteractionDomains, PointerButtonsState, PointerDevice, PointerId, WindowId},
            event_router::EventRouter,
            math::Point,
            scene::{RectNode, SceneNode},
            theme::Theme,
            widget_tree::WidgetTree,
        },
        model::tab_bar::tab_bar_sink,
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::binding_registry::BindingRegistry,
        widgets::{flex::Flex, label::Label},
    };
    use std::{sync::Arc, time::Instant};

    #[test]
    fn document_tabs_live_pose_and_unavailable_animation_are_bounded_and_semantic_free() {
        let selection = tab_bar_sink();
        let reorder = crate::model::tab_bar::tab_reorder_sink();
        let mut bar = TabBar::new(selection.clone()).with_reorder_sink(reorder.clone());
        bar.set_tabs(&[(TabId(1), "One", true), (TabId(2), "Two", true), (TabId(3), "Three", true)]);
        bar.set_close_roles(Vec::new());
        bar.tab_rects = vec![
            RectF::new(0.0, 0.0, 90.0, 28.0),
            RectF::new(90.0, 0.0, 120.0, 28.0),
            RectF::new(210.0, 0.0, 100.0, 28.0),
        ];
        bar.set_active_tab(Some(TabId(1)));
        bar.reorder = Some(ReorderPress {
            pointer:     PointerId::MOUSE,
            source:      TabId(2),
            dragging:    true,
            cancelled:   false,
            destination: Some(Some(TabId(1))),
            grip:        20.25,
            current_x:   44.75,
        });
        bar.reorder_slides = bar
            .tabs
            .iter()
            .map(|tab| ReorderSlide {
                id:       tab.id,
                value:    0.0,
                target:   0.0,
                handle:   None,
                retarget: false,
            })
            .collect();
        let before = (bar.tabs.clone(), bar.active_tab, bar.focus_index, bar.tab_rects.clone());
        bar.update(0.0, &mut UpdateContext::new(None));
        assert_eq!(bar.reorder_offset(1), -65.5, "source follows the current pointer and original grip without interpolation");
        assert_eq!(bar.reorder_offset(0), 120.0, "without Animation the crossed neighbor goes directly to its current gap");
        assert_eq!(bar.reorder_offset(2), 0.0, "uncrossed neighbor is unchanged");
        assert!(!bar.needs_update(), "settled preview does not request idle Update");
        bar.reorder.as_mut().unwrap().destination = Some(None);
        bar.reorder.as_mut().unwrap().current_x = 270.5;
        bar.update(0.0, &mut UpdateContext::new(None));
        assert_eq!(bar.reorder_offset(0), 0.0);
        assert_eq!(bar.reorder_offset(2), -120.0);
        assert_eq!(bar.reorder_offset(1), 160.25);
        bar.cancel_reorder();
        bar.update(0.0, &mut UpdateContext::new(None));
        assert_eq!((bar.tabs.clone(), bar.active_tab, bar.focus_index, bar.tab_rects.clone()), before);
        assert!(!bar.reorder_preview_active());
        assert!(!bar.needs_update());
        assert!(selection.take().is_none() && reorder.take().is_none());
    }

    #[test]
    fn tab_chrome_vertical_allocation_material_caption_and_bounded_focus() {
        fn walk<'a>(nodes: &'a [SceneNode], out: &mut Vec<&'a SceneNode>) {
            for node in nodes {
                out.push(node);
                match node {
                    SceneNode::Clip(n) => walk(&n.children, out),
                    SceneNode::RetainedFragment(n) => walk(&n.children, out),
                    SceneNode::Scroll(n) => walk(&n.children, out),
                    SceneNode::Layer(n) => walk(&n.children, out),
                    _ => {}
                }
            }
        }
        fn outer_corners(nodes: &[&SceneNode]) -> Vec<[f32; 4]> {
            nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Clip(c)
                        if c.children
                            .iter()
                            .any(|n| matches!(n, SceneNode::Rect(r) if r.z_index == LAYER_CONTENT + 2 && r.rect == c.rect)) =>
                    {
                        Some(c.rounded.map_or([0.0; 4], |r| [r.tl, r.tr, r.bl, r.br]))
                    }
                    _ => None,
                })
                .collect()
        }
        let mut custom = Theme::light();
        custom.colors.controls.background_hover = crate::core::paint::Color::from_hex(0xB3C4B7);
        for theme in [
            Theme::light(),
            Theme::dark(),
            Theme::light_with_density(crate::core::theme::DensityMode::Compact),
            custom,
        ] {
            let mut entries = vec![
                TabEntry::new(TabId(1), "One"),
                TabEntry::new(TabId(2), "A longer caption"),
                TabEntry::new(TabId(3), "Unavailable"),
                TabEntry::new(TabId(4), "Icon"),
            ];
            entries[2].enabled = false;
            entries[3].display = TabDisplay::Icon;
            entries[3].icon = Some(crate::core::icon::IconId::FILE);
            let mut bar = TabBar::new(tab_bar_sink()).with_axis(Axis::Vertical);
            bar.set_entries(TabEntries::try_new(entries.clone()).unwrap());
            bar.set_active_tab(Some(TabId(1)));
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(bar), None, 0);
            let owner = tree.widget_id_for_node(root).unwrap();
            let mut text = FontManagerTextEngine::new();
            let icons = crate::core::icons::builtin_registry();
            let mut domains = InteractionDomains::new();
            let mut frames = RetainedSceneTestHarness::new();
            let mut router = EventRouter::new();
            frames.frame_with_appearance(&mut tree, root, Constraints::unbounded(), &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            let natural = tree.get_rect(root).unwrap().size();
            assert!(natural.width < 260.0);
            // Both stock axes reserve the same caption face metrics. Compare actual
            // ordinary horizontal cells rather than copying the shaping algorithm.
            let mut horizontal = TabBar::new(tab_bar_sink());
            horizontal.set_entries(TabEntries::try_new(entries).unwrap());
            let mut horizontal_tree = WidgetTree::new();
            let horizontal_root = horizontal_tree.create_root(Box::new(horizontal), None, 0);
            RetainedSceneTestHarness::new().frame_with_appearance(
                &mut horizontal_tree,
                horizontal_root,
                Constraints::unbounded(),
                &theme,
                &mut text,
                &icons,
                &domains,
                WindowId::PRIMARY,
            );
            let horizontal = horizontal_tree.node(horizontal_root).unwrap().widget.as_any().downcast_ref::<TabBar>().unwrap();
            let reserved_width = horizontal.tab_rects.iter().map(|r| r.width).fold(0.0f32, f32::max);
            assert_eq!(natural.width, reserved_width, "vertical natural width retains the ordinary stock caption reservation");
            let constraints = Constraints::tight(Size::new(260.0, 240.0));
            router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
            {
                let bar = tree.node_mut(root).unwrap().widget.as_any_mut().downcast_mut::<TabBar>().unwrap();
                bar.hovered_index = Some(1);
                bar.focus_index = 3;
            }
            tree.mark_paint_dirty(root);
            let frame = frames.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            let bar = tree.node(root).unwrap().widget.as_any().downcast_ref::<TabBar>().unwrap();
            let geometry = bar.tab_rects.clone();
            assert!(geometry.iter().all(|r| r.width == 260.0));
            for pair in geometry.windows(2) {
                assert_eq!(pair[0].bottom(), pair[1].y);
            }
            assert_eq!(bar.primary_rects, geometry);
            assert_eq!(bar.content_width, natural.height);
            let mut nodes = Vec::new();
            walk(&frame.scene_root, &mut nodes);
            let radius = if theme.is_dark() { 2.0 } else { 3.0 };
            if let Some(recipe) = theme.tab_bar_recipe() {
                assert_eq!(
                    outer_corners(&nodes),
                    vec![[radius, 0.0, 0.0, 0.0], [0.0; 4], [0.0; 4], [0.0, 0.0, radius, 0.0]],
                    "TL/TR/BL/BR: only the outer left corners round"
                );
                for gradient in [&recipe.selected.face, &recipe.hovered.face, &recipe.inactive.face] {
                    assert!(nodes.iter().any(|n| matches!(n, SceneNode::GradientRect(g) if &g.gradient == gradient)));
                }
                assert_eq!(recipe.selected_relief, !theme.is_dark());
                assert_eq!(
                    nodes
                        .iter()
                        .any(|n| matches!(n, SceneNode::GradientRect(g) if g.gradient == recipe.selected_bevel)),
                    recipe.selected_relief,
                    "stock Dark omits the selected bevel while Light retains it"
                );
            } else {
                assert!(
                    nodes
                        .iter()
                        .any(|n| matches!(n, SceneNode::Rect(r) if r.color == theme.colors.controls.background_hover.into()))
                );
            }
            let captions: Vec<_> = nodes
                .iter()
                .filter_map(|n| if let SceneNode::Text(t) = n { Some((t.text.clone(), t.position, t.font_size)) } else { None })
                .collect();
            assert_eq!(captions.len(), 3);
            let padding = if theme.is_dark() { 14.0 } else { theme.geometry.button.padding_x };
            assert!(captions.iter().all(|(_, p, _)| p.x == padding));
            assert!(
                nodes
                    .iter()
                    .any(|n| matches!(n, SceneNode::Text(t) if t.text == "Unavailable" && t.color == theme.colors.typography.muted.into()))
            );
            let marks: Vec<_> = nodes
                .iter()
                .filter_map(|n| match n {
                    SceneNode::RoundedRect(r) if r.z_index == LAYER_CONTENT + 7 => Some((r.rect, 0.0, r.color)),
                    SceneNode::BorderRect(r) if r.z_index == LAYER_CONTENT + 7 => Some((r.rect, r.border_width, r.border_color)),
                    _ => None,
                })
                .collect();
            let [(mark, border, ink)] = marks.as_slice() else { panic!("one bounded focus cue") };
            assert_eq!(mark.intersection(&geometry[3]), Some(*mark));
            if theme.is_dark() && *border > 0.0 {
                assert_eq!((*border, *ink), (2.0, crate::core::paint::Color::from_hex(0x86c1dc).into()));
            } else {
                assert_eq!(*border, 0.0);
                assert!(mark.width <= 6.0);
            }
            {
                let bar = tree.node_mut(root).unwrap().widget.as_any_mut().downcast_mut::<TabBar>().unwrap();
                bar.set_active_tab(Some(TabId(2)));
                bar.hovered_index = None;
            }
            tree.mark_paint_dirty(root);
            let after = frames.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            let mut nodes = Vec::new();
            walk(&after.scene_root, &mut nodes);
            let after_captions: Vec<_> = nodes
                .iter()
                .filter_map(|n| if let SceneNode::Text(t) = n { Some((t.text.clone(), t.position, t.font_size)) } else { None })
                .collect();
            assert_eq!(captions, after_captions);
            assert_eq!(tree.node(root).unwrap().widget.as_any().downcast_ref::<TabBar>().unwrap().tab_rects, geometry);
            frames.frame_with_appearance(&mut tree, root, Constraints::unbounded(), &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            assert_eq!(tree.get_rect(root).unwrap().size(), natural, "allocation does not become natural content extent");
            if theme.ordinary_tab_bar() {
                let bar = tree.node_mut(root).unwrap().widget.as_any_mut().downcast_mut::<TabBar>().unwrap();
                bar.set_entries(TabEntries::try_new(vec![TabEntry::new(TabId(1), "Single")]).unwrap());
                bar.set_active_tab(Some(TabId(1)));
                tree.mark_layout_dirty(root);
                let single = frames.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
                let mut nodes = Vec::new();
                walk(&single.scene_root, &mut nodes);
                assert_eq!(outer_corners(&nodes), vec![[radius, 0.0, radius, 0.0]], "single row rounds both outer left corners and neither rail corner");
            }
        }
    }

    #[test]
    fn tab_entries_checked_refusal_and_identity_reconciliation_are_selection_free() {
        let sink = tab_bar_sink();
        let mut bar = TabBar::new(sink.clone());
        let prepare = |ids: &[(u32, bool)]| {
            TabEntries::try_new(
                ids.iter()
                    .map(|&(id, enabled)| {
                        let mut entry = TabEntry::new(TabId(id), "Repeated caption");
                        entry.enabled = enabled;
                        entry
                    })
                    .collect(),
            )
            .unwrap()
        };
        bar.set_entries(prepare(&[(1, true), (2, true), (3, true), (4, true)]));
        bar.set_active_tab(Some(TabId(1)));
        bar.move_focus(1);
        assert_eq!(bar.roving_target(), Some(TabId(2)));
        bar.set_entries(prepare(&[(4, true), (3, true), (1, true), (2, true)]));
        assert_eq!(bar.roving_target(), Some(TabId(2)));
        bar.set_entries(prepare(&[(4, true), (3, true), (1, true), (2, false), (5, true)]));
        assert_eq!(bar.roving_target(), Some(TabId(5)), "first eligible at/after the former ordinal");
        bar.set_entries(prepare(&[(4, true), (3, true), (1, false)]));
        assert_eq!(bar.roving_target(), Some(TabId(3)), "nearest eligible preceding target");
        let before = (bar.tabs.clone(), bar.focus_index, bar.active_tab, bar.scroll_x, bar.tab_rects.clone());
        bar.set_tabs(&[(TabId(7), "first", true), (TabId(7), "duplicate", true)]);
        assert_eq!((bar.tabs.clone(), bar.focus_index, bar.active_tab, bar.scroll_x, bar.tab_rects.clone()), before);
        assert_eq!(TabEntries::try_new(vec![TabEntry::new(TabId(1), "a"), TabEntry::new(TabId(1), "b")]), Err(TabEntriesError::DuplicateId(TabId(1))));
        let mut icon = TabEntry::new(TabId(9), "Retained icon label");
        icon.display = TabDisplay::Icon;
        assert_eq!(TabEntries::try_new(vec![icon.clone()]), Err(TabEntriesError::MissingIcon(TabId(9))));
        icon.icon = Some(IconId::FILE);
        icon.dirty = true;
        icon.description = Some("  ".into());
        assert_eq!(TabEntries::try_new(vec![icon.clone()]), Err(TabEntriesError::MissingDirtyDescription(TabId(9))));
        icon.description = Some("Unsaved edits".into());
        bar.set_entries(TabEntries::try_new(vec![icon]).unwrap());
        assert_eq!(
            bar.item_semantics(TabId(9)),
            Some(TabItemSemantics {
                label:       "Retained icon label",
                description: Some("Unsaved edits"),
                dirty:       true,
            })
        );
        bar.set_entries(prepare(&[(9, false), (8, false)]));
        assert_eq!(bar.roving_target(), None);
        bar.set_entries(prepare(&[(1, true), (2, true)]));
        assert_eq!(bar.roving_target(), Some(TabId(1)), "no former target starts at the first eligible entry");
        bar.set_entries(TabEntries::default());
        assert_eq!(bar.roving_target(), None);
        assert_eq!(bar.active_tab, Some(TabId(1)), "reconciliation never owns replacement selection");
        assert_eq!(sink.take(), None);
    }

    #[test]
    fn tab_entries_without_former_target_start_at_first_eligible_through_both_ingresses() {
        for legacy in [false, true] {
            for disabled in [false, true] {
                let sink = tab_bar_sink();
                let mut bar = TabBar::new(sink.clone());
                bar.set_active_tab(Some(TabId(99)));
                bar.set_scroll_x(17.0);
                if legacy {
                    bar.set_tabs(if disabled { &[(TabId(7), "Old A", false), (TabId(8), "Old B", false)] } else { &[] });
                    assert_eq!(bar.roving_target(), None);
                    bar.set_tabs(&[(TabId(1), "A", true), (TabId(2), "B", true)]);
                } else {
                    let old = if disabled {
                        vec![
                            TabEntry {
                                enabled: false,
                                ..TabEntry::new(TabId(7), "Old A")
                            },
                            TabEntry {
                                enabled: false,
                                ..TabEntry::new(TabId(8), "Old B")
                            },
                        ]
                    } else {
                        Vec::new()
                    };
                    bar.set_entries(TabEntries::try_new(old).unwrap());
                    assert_eq!(bar.roving_target(), None);
                    bar.set_entries(TabEntries::try_new(vec![TabEntry::new(TabId(1), "A"), TabEntry::new(TabId(2), "B")]).unwrap());
                }
                assert_eq!(bar.roving_target(), Some(TabId(1)), "legacy={legacy} all_disabled={disabled}");
                assert_eq!(bar.active_tab, Some(TabId(99)));
                assert_eq!(bar.scroll_x(), 17.0, "projection alone does not reveal");
                assert_eq!(sink.take(), None, "no selection emission");
            }
        }
    }

    #[test]
    fn tab_bar_composed_axes_measure_real_disabled_suffix_and_clip_hits() {
        use crate::{
            core::composition::{document_tabs, mount},
            widgets::{button::Button, scroll_area::ScrollArea},
        };
        for theme in [Theme::light(), Theme::dark()] {
            for axis in [Axis::Horizontal, Axis::Vertical] {
                for reorder in [false, true] {
                    let sink = tab_bar_sink();
                    let reorder_sink = crate::model::tab_bar::tab_reorder_sink();
                    let mut entries: Vec<_> = (1..=12).map(|id| TabEntry::new(TabId(id), "Repeated caption")).collect();
                    entries[0].display = TabDisplay::Icon;
                    entries[0].icon = Some(IconId::FILE);
                    entries[0].dirty = true;
                    entries[0].description = Some("Unsaved changes".into());
                    entries[1].display = TabDisplay::TextAndIcon;
                    entries[1].icon = Some(IconId::FOLDER);
                    let mut bar = TabBar::new(sink.clone()).with_axis(axis);
                    if reorder {
                        bar = bar.with_reorder_sink(reorder_sink.clone());
                    }
                    bar.set_entries(TabEntries::try_new(entries).unwrap());
                    bar.set_active_tab(Some(TabId(2)));
                    let mut tree = WidgetTree::new();
                    let root = tree.create_root(Box::new(Flex::column()), None, 0);
                    let strip = mount(
                        &mut tree,
                        root,
                        document_tabs(
                            bar,
                            (1..=12)
                                .map(|id| (TabId(id), Button::with_text(if id == 1 { "Close item" } else { "×" }).with_enabled(id != 1)))
                                .collect(),
                        )
                        .unwrap(),
                    )
                    .unwrap();
                    let viewport = tree.children(root)[0];
                    let selector = tree.children(viewport)[0];
                    let disabled = tree.resolve_widget(&strip.close_handle(TabId(1)).unwrap()).unwrap();
                    let last = tree.resolve_widget(&strip.close_handle(TabId(12)).unwrap()).unwrap();
                    let icons = crate::core::icons::builtin_registry();
                    let mut text = FontManagerTextEngine::new();
                    let mut domains = InteractionDomains::new();
                    let mut harness = RetainedSceneTestHarness::new();
                    let mut router = EventRouter::new();
                    let mut bindings = BindingRegistry::new();
                    let frame = harness.frame_with_appearance(
                        &mut tree,
                        root,
                        Constraints::tight(Size::new(240.0, 80.0)),
                        &theme,
                        &mut text,
                        &icons,
                        &domains,
                        WindowId::PRIMARY,
                    );
                    assert!(frame.scene_built);
                    let control = tree.node(selector).unwrap().widget.as_any().downcast_ref::<TabBar>().unwrap();
                    assert!(!control.wants_scroll());
                    let primary = control.primary_rect(TabId(1)).unwrap();
                    let origin = tree.get_absolute_paint_rect(selector).unwrap();
                    let suffix = tree.get_absolute_paint_rect(disabled).unwrap();
                    assert_eq!(primary.right(), suffix.x - origin.x);
                    assert!(suffix.width > 20.0 && suffix.height > 0.0, "measure the real configured Button");
                    assert!(!primary.intersects(&suffix.translate(-origin.x, -origin.y)));
                    assert_eq!(control.item_semantics(TabId(1)).unwrap().label, "Repeated caption");
                    assert_eq!(control.item_semantics(TabId(1)).unwrap().description, Some("Unsaved changes"));
                    let area = tree.node(viewport).unwrap().widget.as_any().downcast_ref::<ScrollArea>().unwrap();
                    assert!(area.wants_scroll());
                    let last_rect = tree.get_absolute_paint_rect(last).unwrap();
                    let hit = tree.hit_test(last_rect.center().x, last_rect.center().y);
                    assert!(hit.is_none_or(|hit| hit.widget_id != tree.widget_id_for_node(last).unwrap()), "clipped Close is not a hit target");
                    let time = Instant::now();
                    for position in [suffix.center(), primary.translate(origin.x, origin.y).center()] {
                        for down in [true, false] {
                            let event = if down {
                                FusedInputEvent::PointerDown {
                                    window_id: WindowId::PRIMARY,
                                    time,
                                    pos: position,
                                    button: PointerButton::Primary,
                                    device: PointerDevice::Mouse,
                                    click_count: 1,
                                }
                            } else {
                                FusedInputEvent::PointerUp {
                                    window_id: WindowId::PRIMARY,
                                    time,
                                    pos: position,
                                    button: PointerButton::Primary,
                                    device: PointerDevice::Mouse,
                                }
                            };
                            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
                            if down && position != suffix.center() {
                                assert_eq!(
                                    sink.get(),
                                    if reorder && axis == Axis::Horizontal { None } else { Some(TabId(1)) },
                                    "only the authored horizontal role defers primary selection"
                                );
                            }
                        }
                        if position == suffix.center() {
                            assert_eq!(sink.take(), None, "disabled suffix never becomes primary selection");
                            assert!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
                        } else {
                            assert_eq!(sink.take(), Some(TabId(1)));
                        }
                        assert!(reorder_sink.take().is_none(), "click/suffix does not emit reorder");
                    }
                }
            }
        }
    }

    #[test]
    fn tab_bar_compact_focus_mark_fits_caption_reserve() {
        use crate::core::{text_engine::TextEngine, theme::DensityMode};

        let theme = Theme::light_with_density(DensityMode::Compact);
        let mut control = TabBar::new(tab_bar_sink());
        control.set_tabs(&[(TabId(1), "I", true)]);
        control.set_active_tab(Some(TabId(1)));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(control), None, 0);
        let owner = tree.widget_id_for_node(root).unwrap();
        let mut text = FontManagerTextEngine::new();
        text.set_scale(1.0);
        let icons = crate::core::icons::builtin_registry();
        let constraints = Constraints::tight(Size::new(80.0, theme.geometry.button.height));
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut harness = RetainedSceneTestHarness::new();
        harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
        let frame = harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        assert!(frame.scene_built && !frame.needs_next_frame);

        let fragment = harness.local_fragment(owner).unwrap();
        let [SceneNode::Clip(clip)] = fragment.as_ref() else {
            panic!("TabBar viewport");
        };
        let caption = clip
            .children
            .iter()
            .find_map(|node| match node {
                SceneNode::Text(text) => Some(text.position),
                _ => None,
            })
            .unwrap();
        let marks: Vec<_> = clip
            .children
            .iter()
            .filter_map(|node| match node {
                SceneNode::RoundedRect(mark) if mark.z_index == LAYER_CONTENT + 7 => Some(mark),
                _ => None,
            })
            .collect();
        let old_x = (caption.x - 2.0 - 3.0).round();
        assert!(old_x < clip.rect.x + 2.0, "this Compact allocation rejected the old dot");
        assert_eq!(marks.len(), 1);
        let mark = marks[0];
        assert_eq!((mark.rect.width, mark.rect.height), (2.0, 2.0));
        assert_eq!(mark.color, theme.tab_focus_color().into());
        assert!(mark.rect.x >= clip.rect.x + 1.0);
        assert!(mark.rect.right() + 1.0 <= caption.x);
        assert_eq!(mark.rect.center().y, clip.rect.center().y);

        // The same placement keeps the cue visible if scrolling crops the leading reserve,
        // and if the viewport is too narrow to expose a side reserve at all.
        let face = RectF::new(0.0, 1.0, 14.0, 22.0);
        let caption = RectF::new(4.0, 5.0, 6.0, 14.0);
        let (scrolled, _) = tab_focus_mark(face, RectF::new(0.0, 0.0, 4.0, 24.0), caption.translate(5.0, 0.0), 12.0, 1.0, 1.0).unwrap();
        assert_eq!(scrolled, RectF::new(2.0, 11.0, 2.0, 2.0));
        let (trailing, _) = tab_focus_mark(face, RectF::new(3.0, 0.0, 11.0, 24.0), caption, 12.0, 1.0, 1.0).unwrap();
        assert_eq!(trailing, RectF::new(11.0, 11.0, 2.0, 2.0));
        let (line, _) = tab_focus_mark(face, RectF::new(4.0, 0.0, 6.0, 24.0), caption, 12.0, 1.0, 1.0).unwrap();
        assert_eq!(line, RectF::new(4.0, 4.0, 6.0, 1.0));
        assert!(!line.intersects(&caption));
    }

    #[test]
    fn tab_bar_keyboard_navigation_skips_disabled_boundaries() {
        use crate::core::{
            event::{Modifiers, PhysicalKeyCode},
            text_engine::TextEngine,
        };

        fn bar(tree: &WidgetTree, node: NodeId) -> &TabBar {
            tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
        }
        fn clipped(nodes: &[SceneNode]) -> (RectF, &[SceneNode]) {
            let [SceneNode::Clip(clip)] = nodes else {
                panic!("tab navigation must keep the existing viewport clip")
            };
            (clip.rect, &clip.children)
        }

        let tabs = [
            (TabId(1), "Disabled start", false),
            (TabId(2), "First", true),
            (TabId(3), "Disabled middle", false),
            (TabId(4), "Second", true),
            (TabId(5), "Disabled end", false),
        ];
        let mut theme = Theme::dark();
        theme.colors.borders.focus = crate::core::paint::Color::from_hex(0x83969e);
        let mut text = FontManagerTextEngine::new();
        let sink = tab_bar_sink();
        let mut control = TabBar::new(sink.clone());
        control.set_tabs(&tabs);
        control.set_active_tab(Some(TabId(2)));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(12.0)), None, 0);
        let node = tree.add_child(root, Box::new(control), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("Unchanged peer")), None, 1);
        let owners = [root, node, peer].map(|id| tree.node(id).unwrap().id);
        let geometry = |tree: &WidgetTree| {
            [root, node, peer].map(|id| {
                let entry = tree.node(id).unwrap();
                (entry.id, entry.widget.id(), tree.get_absolute_paint_rect(id).unwrap(), entry.layout_epoch)
            })
        };
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let icons = crate::core::icons::builtin_registry();
        let mut harness = RetainedSceneTestHarness::new();
        let wide = Size::new(600.0, 120.0);
        harness.frame_with_appearance(&mut tree, root, Constraints::tight(wide), &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        let measured = bar(&tree, node);
        assert!(measured.content_width <= wide.width);
        let width = measured.tab_rects[1].right();
        let constraints = Constraints::tight(Size::new(width, 120.0));
        let frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine, domains: &InteractionDomains| {
            harness.frame_with_appearance(tree, root, constraints, &theme, text, &icons, domains, WindowId::PRIMARY)
        };
        frame(&mut tree, &mut harness, &mut text, &domains);
        let geometry_before = geometry(&tree);
        let origin = tree.get_absolute_paint_rect(node).unwrap();
        let rects = bar(&tree, node).tab_rects.clone();
        let definitions = bar(&tree, node).tabs.clone();
        let content_width = bar(&tree, node).content_width;
        assert!(rects[1].x + rects[1].width <= origin.width);
        assert!(rects[3].x + rects[3].width > origin.width);
        assert!(rects[3].width <= origin.width);
        assert!(content_width > origin.width);
        let hit_point = Point::new(origin.x + 1.0, origin.y + origin.height * 0.5);
        let hit = |tree: &WidgetTree| {
            let hit = tree.hit_test(hit_point.x, hit_point.y).unwrap();
            (hit.widget_id, hit.local_pos, hit.absolute_bounds)
        };
        let hit_before = hit(&tree);
        let peer_fragment = harness.local_fragment(owners[2]).unwrap();
        let root_fragment = harness.local_fragment(owners[0]).unwrap();
        let check_target = |tree: &WidgetTree, fragment: &[SceneNode], expected: TabId| {
            let control = bar(tree, node);
            let (clip, contents) = clipped(fragment);
            assert_eq!(clip, origin);
            let borders = contents
                .iter()
                .filter_map(|node| match node {
                    SceneNode::BorderRect(border) if border.z_index == LAYER_FOCUS => Some(border),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(borders.len(), 1, "an enabled navigation target must keep its06 cue");
            let current = &control.tabs[control.focus_index];
            assert_eq!(current.id, expected);
            assert!(current.enabled);
            let target = rects[control.focus_index];
            let target = RectF::new(origin.x + target.x - control.scroll_x, origin.y + target.y, target.width, target.height);
            assert_eq!(borders[0].rect, target);
            assert_eq!(borders[0].border_color, theme.colors.borders.focus.into());
            assert_eq!(borders[0].border_width, theme.focus_ring.focused_width);
            assert!(target.x >= clip.x && target.x + target.width <= clip.x + clip.width);
            assert!(target.y >= clip.y && target.y + target.height <= clip.y + clip.height);
            let selected = contents
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Rect(stripe) if stripe.z_index == LAYER_CONTENT + 1 => Some(stripe),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(selected.len(), 1);
            assert_eq!(selected[0].rect.x, origin.x + rects[1].x - control.scroll_x);
            assert_eq!(selected[0].rect.width, rects[1].width);
            assert_eq!(selected[0].color, theme.colors.borders.focus.into());
            assert!(selected[0].z_index < borders[0].z_index);
            assert_eq!(control.active_tab, Some(TabId(2)));
            assert_eq!(control.tabs, definitions);
            assert_eq!(control.tab_rects, rects);
            assert_eq!(control.content_width, content_width);
            assert_eq!(control.viewport_width, origin.width);
        };

        router.request_focus_for_widget(&mut tree, owners[1], domains.primary_state_mut());
        let focused = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(focused.scene_built && !focused.needs_next_frame);
        assert_eq!(bar(&tree, node).focus_index, 1);
        check_target(&tree, &harness.local_fragment(owners[1]).unwrap(), TabId(2));
        let settled = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!settled.scene_built && !settled.needs_next_frame);
        assert!(router.continuous_frames_requested());
        router.reset_continuous_frames_request();
        let mut previous_scroll = bar(&tree, node).scroll_x;

        for (key_code, physical_key, expected, boundary) in [
            (KeyCode::Left, PhysicalKeyCode::ArrowLeft, TabId(2), true),
            (KeyCode::Right, PhysicalKeyCode::ArrowRight, TabId(4), false),
            (KeyCode::Right, PhysicalKeyCode::ArrowRight, TabId(4), true),
            (KeyCode::Left, PhysicalKeyCode::ArrowLeft, TabId(2), false),
        ] {
            router.route_input_event(
                &mut tree,
                FusedInputEvent::KeyDown {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    key_code,
                    physical_key,
                    reservation: None,
                    modifiers: Modifiers::default(),
                    repeat: false,
                },
                Some(root),
                &mut text,
                None,
                domains.primary_state_mut(),
                &mut bindings,
            );
            assert!(tree.node(node).unwrap().dirty_paint);
            assert!(tree.node(root).unwrap().dirty_composition);
            assert!(!tree.node(node).unwrap().dirty_layout);
            let current = frame(&mut tree, &mut harness, &mut text, &domains);
            let fragment = harness.local_fragment(owners[1]).unwrap();
            let control = bar(&tree, node);
            eprintln!(
                "key={key_code:?} index={} id={:?} enabled={} scroll={} focus_borders={}",
                control.focus_index,
                control.tabs[control.focus_index].id,
                control.tabs[control.focus_index].enabled,
                control.scroll_x,
                clipped(&fragment)
                    .1
                    .iter()
                    .filter(|node| matches!(node, SceneNode::BorderRect(border) if border.z_index == LAYER_FOCUS))
                    .count()
            );
            check_target(&tree, &fragment, expected);
            assert!(current.scene_built && !current.needs_next_frame);
            if boundary {
                assert_eq!(control.scroll_x, previous_scroll);
            }
            if expected == TabId(4) {
                assert!(control.scroll_x > 0.0);
            }
            previous_scroll = control.scroll_x;
            assert_eq!(sink.take(), None);
            assert_eq!(domains.primary_state().focus_manager.focused(), Some(owners[1]));
            assert!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
            assert_eq!(geometry(&tree), geometry_before);
            assert_eq!(hit(&tree), hit_before);
            assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(owners[2]).unwrap()));
            assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(owners[0]).unwrap()));
            // Consumed boundary arrows may repaint under the unchanged router policy.
            let idle = frame(&mut tree, &mut harness, &mut text, &domains);
            assert!(!idle.scene_built && !idle.visual_changed && !idle.needs_next_frame);
            assert!(Arc::ptr_eq(&fragment, &harness.local_fragment(owners[1]).unwrap()));
            assert!(!router.continuous_frames_requested());
        }
    }

    #[test]
    fn tab_bar_focus_cue_tracks_framework_owner_and_internal_target() {
        use crate::core::event::UiInteractionPolicy;

        fn bar(tree: &WidgetTree, node: NodeId) -> &TabBar {
            tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
        }
        fn clipped(nodes: &[SceneNode]) -> (RectF, &[SceneNode]) {
            let [SceneNode::Clip(clip)] = nodes else {
                panic!("the complete tab projection must stay inside its existing clip")
            };
            (clip.rect, &clip.children)
        }
        fn composition(frame: &crate::core::app::RetainedSceneTestFrame) -> Arc<[SceneNode]> {
            let [SceneNode::RetainedFragment(root)] = frame.scene_root.as_slice() else {
                panic!()
            };
            root.children.clone()
        }

        let sink = tab_bar_sink();
        let mut control = TabBar::new(sink.clone());
        control.set_tabs(&[(TabId(1), "Selected content", true), (TabId(2), "Other target", true)]);
        control.set_active_tab(Some(TabId(1)));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(12.0)), None, 0);
        let node = tree.add_child(root, Box::new(control), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("Unchanged sibling")), None, 1);
        let owners = [root, node, peer].map(|id| tree.node(id).unwrap().id);
        let geometry = |tree: &WidgetTree| {
            [root, node, peer].map(|id| {
                let entry = tree.node(id).unwrap();
                (entry.id, entry.widget.id(), tree.get_absolute_paint_rect(id).unwrap(), entry.layout_epoch)
            })
        };
        let stable_state = |tree: &WidgetTree| {
            let value = bar(tree, node);
            (
                value.tabs.clone(),
                value.active_tab,
                value.disabled,
                value.tab_rects.clone(),
                value.scroll_x,
                value.content_width,
                value.viewport_width,
                value.hovered_index,
            )
        };
        let paint_state = |tree: &WidgetTree| (stable_state(tree), bar(tree, node).focus_index);
        let theme = Theme::dark();
        let mut text = FontManagerTextEngine::new();
        let icons = crate::core::icons::builtin_registry();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let mut harness = RetainedSceneTestHarness::new();
        let frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine, domains: &InteractionDomains| {
            harness.frame_with_appearance(tree, root, Constraints::tight(Size::new(500.0, 120.0)), &theme, text, &icons, domains, WindowId::PRIMARY)
        };
        let rest = |fragment: &[SceneNode]| {
            let (_, contents) = clipped(fragment);
            let rects = contents
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Rect(rect) => Some((rect.rect, rect.color, rect.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let labels = contents
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Text(label) => Some((label.text.clone(), label.position, label.font_size, label.color, label.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            (rects, labels)
        };
        let initial = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(initial.scene_built && !initial.needs_next_frame);
        let baseline = harness.local_fragment(owners[1]).unwrap();
        let ordinary = rest(&baseline);
        let origin = tree.get_absolute_paint_rect(node).unwrap();
        let targets = bar(&tree, node)
            .tab_rects
            .iter()
            .map(|rect| RectF::new(origin.x + rect.x - bar(&tree, node).scroll_x, origin.y + rect.y, rect.width, rect.height))
            .collect::<Vec<_>>();
        let geometry_before = geometry(&tree);
        let state_before = stable_state(&tree);
        let hit_points = targets
            .iter()
            .map(|rect| Point::new(rect.x + 1.0, rect.y + rect.height * 0.5))
            .collect::<Vec<_>>();
        let hits = |tree: &WidgetTree| {
            hit_points
                .iter()
                .map(|pos| {
                    let hit = tree.hit_test(pos.x, pos.y).unwrap();
                    (hit.widget_id, hit.local_pos, hit.absolute_bounds)
                })
                .collect::<Vec<_>>()
        };
        let hits_before = hits(&tree);
        assert!(hits_before.iter().all(|hit| hit.0 == owners[1]));
        let rail = ordinary.0.iter().filter(|rect| rect.2 == LAYER_CONTENT + 1).collect::<Vec<_>>();
        assert_eq!(rail.len(), 1);
        assert_eq!(rail[0].0.x, origin.x);
        assert_eq!(rail[0].0.width, origin.width);
        assert_eq!(rail[0].0.bottom(), targets[0].bottom().round());
        assert_eq!(rail[0].1, crate::core::paint::Color::from_hex(0x2c2e30).into());
        let check_projection = |fragment: &[SceneNode], target: Option<usize>| {
            let (clip, contents) = clipped(fragment);
            assert_eq!(clip, origin);
            assert!(!contents.iter().any(|node| matches!(node, SceneNode::BorderRect(_))));
            let marks = contents
                .iter()
                .filter_map(|node| match node {
                    SceneNode::RoundedRect(mark) if mark.z_index == LAYER_CONTENT + 7 => Some((mark.rect, mark.color, mark.radius, None, mark.z_index)),
                    SceneNode::Clip(clip) => match clip.children.as_slice() {
                        [SceneNode::BorderRect(mark)] if mark.z_index == LAYER_CONTENT + 7 => {
                            assert_eq!(clip.rect, mark.rect);
                            Some((mark.rect, mark.border_color, mark.radius, Some(mark.border_width), mark.z_index))
                        }
                        _ => None,
                    },
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(marks.len(), usize::from(target.is_some()), "current keyboard target needs one cue, including on the selected tab");
            if let Some(index) = target {
                let (mark, color, radius, stroke, layer) = marks[0];
                assert_eq!(mark.intersection(&targets[index]), Some(mark));
                assert_eq!(color, crate::core::paint::Color::from_hex(0x86c1dc).into());
                if let Some(stroke) = stroke {
                    assert!((1.0..=2.0).contains(&stroke));
                    assert!(mark.width > 2.0 * stroke && mark.height > 2.0 * stroke);
                } else {
                    assert_eq!(mark.size(), Size::new(2.0, 2.0));
                    assert_eq!(radius, 1.0);
                }
                assert!(ordinary.0.iter().all(|rect| rect.2 < layer));
                assert!(ordinary.1.iter().all(|label| label.4 < layer));
            }
            assert_eq!(rest(fragment), ordinary);
        };
        check_projection(&baseline, None);
        assert_eq!(sink.take(), None);
        let peer_fragment = harness.local_fragment(owners[2]).unwrap();
        let root_fragment = harness.local_fragment(owners[0]).unwrap();
        let changed =
            |frame: &crate::core::app::RetainedSceneTestFrame, harness: &RetainedSceneTestHarness, previous: &Arc<[SceneNode]>, composed: &Arc<[SceneNode]>| {
                assert!(frame.scene_built && !frame.needs_next_frame);
                assert!(!Arc::ptr_eq(previous, &harness.local_fragment(owners[1]).unwrap()));
                let next = composition(frame);
                assert!(!Arc::ptr_eq(composed, &next));
                assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(owners[2]).unwrap()));
                assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(owners[0]).unwrap()));
                next
            };
        let mut previous = baseline;
        let mut composed = composition(&initial);

        router.request_focus_for_widget(&mut tree, owners[1], domains.primary_state_mut());
        assert_eq!(bar(&tree, node).focus_index, 0);
        let before_paint = paint_state(&tree);
        let focused = frame(&mut tree, &mut harness, &mut text, &domains);
        let fragment = harness.local_fragment(owners[1]).unwrap();
        check_projection(&fragment, Some(0));
        assert_eq!(paint_state(&tree), before_paint);
        composed = changed(&focused, &harness, &previous, &composed);
        previous = fragment;
        let idle = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!idle.scene_built && !idle.needs_next_frame);
        assert!(Arc::ptr_eq(&previous, &harness.local_fragment(owners[1]).unwrap()));

        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        Instant::now(),
                pos:         hit_points[1],
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            },
            Some(root),
            &mut text,
            None,
            domains.primary_state_mut(),
            &mut bindings,
        );
        assert_eq!(bar(&tree, node).focus_index, 1);
        assert_eq!(sink.take(), Some(TabId(2)));
        let before_paint = paint_state(&tree);
        let moved = frame(&mut tree, &mut harness, &mut text, &domains);
        let fragment = harness.local_fragment(owners[1]).unwrap();
        check_projection(&fragment, Some(1));
        assert_eq!(paint_state(&tree), before_paint);
        assert_eq!(bar(&tree, node).active_tab, Some(TabId(1)));
        assert_eq!(sink.take(), None);
        assert!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
        composed = changed(&moved, &harness, &previous, &composed);
        previous = fragment;

        router.clear_focus(&mut tree, domains.primary_state_mut());
        let before_paint = paint_state(&tree);
        let lost = frame(&mut tree, &mut harness, &mut text, &domains);
        let fragment = harness.local_fragment(owners[1]).unwrap();
        check_projection(&fragment, None);
        assert_eq!(paint_state(&tree), before_paint);
        composed = changed(&lost, &harness, &previous, &composed);
        previous = fragment;

        // Publish actual framework ownership without a widget lifecycle mirror or manual dirtying.
        domains.primary_state_mut().focus_manager.set_focus(Some(owners[1]));
        assert!(!tree.node(node).unwrap().dirty_paint);
        assert_eq!(bar(&tree, node).focus_index, 1);
        let before_paint = paint_state(&tree);
        let published = frame(&mut tree, &mut harness, &mut text, &domains);
        let fragment = harness.local_fragment(owners[1]).unwrap();
        check_projection(&fragment, Some(1));
        assert_eq!(paint_state(&tree), before_paint);
        composed = changed(&published, &harness, &previous, &composed);
        previous = fragment;

        let mut pointer_domains = InteractionDomains::with_ui_interaction_policy(UiInteractionPolicy::PointerDriven);
        router.request_focus_for_widget(&mut tree, owners[1], pointer_domains.primary_state_mut());
        assert_eq!(pointer_domains.primary_state().focus_manager.focused(), Some(owners[1]));
        let before_paint = paint_state(&tree);
        let pointer = frame(&mut tree, &mut harness, &mut text, &pointer_domains);
        let fragment = harness.local_fragment(owners[1]).unwrap();
        check_projection(&fragment, None);
        assert_eq!(paint_state(&tree), before_paint);
        changed(&pointer, &harness, &previous, &composed);
        // The harness does not consume the router's one-shot focus-change request.
        assert!(router.continuous_frames_requested());
        router.reset_continuous_frames_request();
        let idle = frame(&mut tree, &mut harness, &mut text, &pointer_domains);
        assert!(!idle.scene_built && !idle.visual_changed && !idle.needs_next_frame);
        assert!(Arc::ptr_eq(&fragment, &harness.local_fragment(owners[1]).unwrap()));
        assert!(!router.continuous_frames_requested());
        assert_eq!(stable_state(&tree), state_before);
        assert_eq!(geometry(&tree), geometry_before);
        assert_eq!(hits(&tree), hits_before);
        assert_eq!(sink.take(), None);
    }

    #[test]
    fn tab_bar_hover_repaints_only_changed_retained_owner() {
        fn bar(tree: &WidgetTree, node: NodeId) -> &TabBar {
            tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
        }
        fn surfaces(nodes: &[SceneNode]) -> Vec<RectNode> {
            let mut result = Vec::new();
            for node in nodes {
                match node {
                    SceneNode::Clip(clip) => result.extend(surfaces(&clip.children)),
                    SceneNode::RetainedFragment(fragment) => result.extend(surfaces(&fragment.children)),
                    SceneNode::Rect(surface) if surface.z_index == LAYER_CONTENT => result.push(surface.clone()),
                    _ => {}
                }
            }
            result
        }
        fn labels(nodes: &[SceneNode]) -> Vec<(String, Point, f32)> {
            let mut result = Vec::new();
            for node in nodes {
                match node {
                    SceneNode::Clip(clip) => result.extend(labels(&clip.children)),
                    SceneNode::RetainedFragment(fragment) => result.extend(labels(&fragment.children)),
                    SceneNode::Text(label) => result.push((label.text.clone(), label.position, label.font_size)),
                    _ => {}
                }
            }
            result
        }
        fn composition(frame: &crate::core::app::RetainedSceneTestFrame) -> Arc<[SceneNode]> {
            let SceneNode::RetainedFragment(root) = &frame.scene_root[0] else { panic!() };
            root.children.clone()
        }

        let sink = tab_bar_sink();
        let mut control = TabBar::new(sink.clone());
        control.set_tabs(&[
            (TabId(1), "Active", true),
            (TabId(2), "First inactive", true),
            (TabId(3), "Second inactive", true),
            (TabId(4), "Disabled", false),
        ]);
        control.set_active_tab(Some(TabId(1)));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(12.0)), None, 0);
        let node = tree.add_child(root, Box::new(control), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("Unchanged sibling")), None, 1);
        let owners = [root, node, peer].map(|id| tree.node(id).unwrap().id);
        let geometry = |tree: &WidgetTree| {
            [root, node, peer].map(|id| {
                let entry = tree.node(id).unwrap();
                (entry.id, entry.widget.id(), tree.get_absolute_paint_rect(id).unwrap(), entry.layout_epoch)
            })
        };
        let state = |tree: &WidgetTree| {
            let value = bar(tree, node);
            (
                value.tabs.clone(),
                value.active_tab,
                value.focus_index,
                value.disabled,
                value.tab_rects.clone(),
                value.scroll_x,
                value.content_width,
                value.viewport_width,
            )
        };
        let mut theme = Theme::dark();
        theme.colors.controls.background_hover = crate::core::paint::Color::from_hex(0x45484a);
        let mut text = FontManagerTextEngine::new();
        let icons = crate::core::icons::builtin_registry();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let mut harness = RetainedSceneTestHarness::new();
        let frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine, domains: &InteractionDomains| {
            harness.frame_with_appearance(tree, root, Constraints::tight(Size::new(700.0, 120.0)), &theme, text, &icons, domains, WindowId::PRIMARY)
        };
        let initial = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(initial.scene_built && !initial.needs_next_frame);
        let geometry_before = geometry(&tree);
        let state_before = state(&tree);
        let origin = tree.get_absolute_paint_rect(node).unwrap();
        let rects = bar(&tree, node).tab_rects.clone();
        assert!(rects[3].x + rects[3].width <= origin.width);
        let baseline = harness.local_fragment(owners[1]).unwrap();
        let label_geometry = labels(&baseline);
        let peer_fragment = harness.local_fragment(owners[2]).unwrap();
        let root_fragment = harness.local_fragment(owners[0]).unwrap();
        let check_visual = |fragment: &[SceneNode], hovered: Option<usize>| {
            assert!(fragment.iter().any(|node| matches!(node, SceneNode::Clip(clip) if clip.rect == origin)));
            let actual = surfaces(fragment);
            assert_eq!(actual.len(), rects.len());
            for (index, surface) in actual.iter().enumerate() {
                let tab = rects[index];
                assert_eq!(surface.rect, RectF::new(origin.x + tab.x, origin.y + tab.y, tab.width, tab.height));
                let color = if index == 0 {
                    theme.colors.controls.background_pressed
                } else if hovered == Some(index) && index != 3 {
                    theme.colors.controls.background_hover
                } else {
                    theme.colors.controls.background
                };
                assert_eq!(surface.color, color.into(), "retained tab {index} must show current hover {hovered:?}");
            }
            assert_eq!(labels(fragment), label_geometry);
        };
        check_visual(&baseline, None);
        let time = Instant::now();
        let route = |pos: Point,
                     tree: &mut WidgetTree,
                     router: &mut EventRouter,
                     text: &mut FontManagerTextEngine,
                     domains: &mut InteractionDomains,
                     bindings: &mut BindingRegistry| {
            router.route_input_event(
                tree,
                FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time,
                    pos,
                    delta: (0.0, 0.0),
                    device: PointerDevice::Mouse,
                    buttons: PointerButtonsState {
                        primary:   false,
                        secondary: false,
                        auxiliary: false,
                    },
                },
                Some(root),
                text,
                None,
                domains.primary_state_mut(),
                bindings,
            )
        };
        let point = |index: usize, inset: f32| Point::new(origin.x + rects[index].x + inset, origin.y + rects[index].height * 0.5);
        router.reset_continuous_frames_request();
        route(point(1, 2.0), &mut tree, &mut router, &mut text, &mut domains, &mut bindings);
        let entry_requested_frames = router.continuous_frames_requested();
        assert_eq!(domains.primary_state().hovered_widget, Some(owners[1]));
        let entered = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(entered.scene_built && !entered.needs_next_frame);
        let mut previous = harness.local_fragment(owners[1]).unwrap();
        check_visual(&previous, Some(1));
        let mut composed = composition(&entered);
        let idle = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!idle.scene_built && !idle.needs_next_frame);

        for (pos, expected, changed) in [
            (point(2, 2.0), Some(2), true),
            (point(2, rects[2].width - 2.0), Some(2), false),
            (Point::new(origin.x - 2.0, origin.y - 2.0), None, true),
        ] {
            router.reset_continuous_frames_request();
            let old_owner = domains.primary_state().hovered_widget;
            route(pos, &mut tree, &mut router, &mut text, &mut domains, &mut bindings);
            let dirty = tree.node(node).unwrap().dirty_paint;
            let ancestor_dirty = tree.node(root).unwrap().dirty_composition;
            let requested_frames = router.continuous_frames_requested();
            assert_eq!(bar(&tree, node).hovered_index, expected);
            assert_eq!(domains.primary_state().hovered_widget, expected.map(|_| owners[1]));
            if expected.is_some() {
                assert_eq!(old_owner, Some(owners[1]));
            }
            let current = frame(&mut tree, &mut harness, &mut text, &domains);
            let fragment = harness.local_fragment(owners[1]).unwrap();
            eprintln!(
                "hover={expected:?} same_owner={} owner_dirty={dirty} ancestor_dirty={ancestor_dirty} scene_built={} local_reused={} router_frames={requested_frames}",
                old_owner == domains.primary_state().hovered_widget,
                current.scene_built,
                Arc::ptr_eq(&previous, &fragment)
            );
            // Assert the actual retained visual first, so the pre-fix failure isolates staleness.
            check_visual(&fragment, expected);
            assert_eq!(dirty, changed);
            assert_eq!(ancestor_dirty, changed);
            assert_eq!(current.scene_built, changed);
            assert!(!current.needs_next_frame && !requested_frames && !entry_requested_frames);
            if changed {
                assert!(!Arc::ptr_eq(&previous, &fragment));
                let next_composed = composition(&current);
                assert!(!Arc::ptr_eq(&composed, &next_composed));
                composed = next_composed;
            } else {
                assert!(Arc::ptr_eq(&previous, &fragment));
                assert!(!current.visual_changed);
            }
            assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(owners[2]).unwrap()));
            assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(owners[0]).unwrap()));
            assert_eq!(geometry(&tree), geometry_before);
            assert_eq!(state(&tree), state_before);
            assert_eq!(sink.get(), None);
            assert_eq!(domains.primary_state().focus_manager.focused(), None);
            assert!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
            previous = fragment;
        }
        let idle = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!idle.scene_built && !idle.visual_changed && !idle.needs_next_frame);
        assert!(Arc::ptr_eq(&previous, &harness.local_fragment(owners[1]).unwrap()));
        assert!(!router.continuous_frames_requested());

        // An already-empty direct leave is independently a no-op.
        let tree_ptr = &mut tree as *mut WidgetTree;
        let mut cx = EventContext::new(owners[1], tree_ptr, 0, std::ptr::null_mut(), None, None, false, false, domains.primary_state().keyboard_mode);
        tree.node_mut(node).unwrap().widget.on_hover_leave(&mut cx);
        assert!(!cx.continuous_frames_requested());
        assert!(!tree.node(node).unwrap().dirty_paint && !tree.node(root).unwrap().dirty_composition);
        assert_eq!(sink.get(), None);
    }

    #[test]
    fn tab_bar_keyboard_activation_requests_frames_only_for_selection_intent() {
        use crate::core::event::{Modifiers, PhysicalKeyCode};

        fn bar(tree: &WidgetTree, node: NodeId) -> &TabBar {
            tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
        }
        fn bar_mut(tree: &mut WidgetTree, node: NodeId) -> &mut TabBar {
            tree.node_mut(node).unwrap().widget.as_any_mut().downcast_mut().unwrap()
        }
        let tabs = [(TabId(1), "Active", true), (TabId(2), "Other", true), (TabId(3), "Disabled", false)];
        let sink = tab_bar_sink();
        let mut control = TabBar::new(sink.clone());
        control.set_tabs(&tabs);
        control.set_active_tab(Some(TabId(1)));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(12.0)), None, 0);
        let node = tree.add_child(root, Box::new(control), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("Unchanged peer")), None, 1);
        let [root_id, owner, peer_id] = [root, node, peer].map(|id| tree.node(id).unwrap().id);
        let geometry = |tree: &WidgetTree| {
            [root, node, peer].map(|id| {
                let entry = tree.node(id).unwrap();
                (entry.id, entry.widget.id(), tree.get_absolute_paint_rect(id).unwrap(), entry.layout_epoch)
            })
        };
        let projection = |tree: &WidgetTree| {
            let value = bar(tree, node);
            (
                value.active_tab,
                value.focus_index,
                value.tabs.clone(),
                value.tab_rects.clone(),
                value.scroll_x,
                value.content_width,
                value.viewport_width,
                value.hovered_index,
                value.disabled,
            )
        };
        let theme = Theme::default();
        let icons = crate::core::icons::builtin_registry();
        let mut text = FontManagerTextEngine::new();
        let mut harness = RetainedSceneTestHarness::new();
        let mut router = EventRouter::new();
        let mut domains = InteractionDomains::new();
        let mut bindings = BindingRegistry::new();
        let frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine, domains: &InteractionDomains| {
            harness.frame_with_appearance(tree, root, Constraints::tight(Size::new(400.0, 120.0)), &theme, text, &icons, domains, WindowId::PRIMARY)
        };
        frame(&mut tree, &mut harness, &mut text, &domains);
        let bounds = geometry(&tree);
        let origin = bounds[1].2;
        let hit = |tree: &WidgetTree| {
            let hit = tree.hit_test(origin.x + 1.0, origin.y + 1.0).unwrap();
            (hit.widget_id, hit.local_pos, hit.absolute_bounds)
        };
        let original_hit = hit(&tree);
        router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
        assert!(router.continuous_frames_requested());
        let focused = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(focused.scene_built && !focused.needs_next_frame);
        let settled = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!settled.scene_built && !settled.needs_next_frame);
        router.reset_continuous_frames_request();
        assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
        assert_eq!((bar(&tree, node).active_tab, bar(&tree, node).focus_index), (Some(TabId(1)), 0));
        let root_fragment = harness.local_fragment(root_id).unwrap();
        let peer_fragment = harness.local_fragment(peer_id).unwrap();
        let active_fragment = harness.local_fragment(owner).unwrap();
        let before = projection(&tree);
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), None));
        assert_eq!(sink.get(), None);
        assert!(!router.continuous_frames_requested(), "already-active keyboard activation must not request a frame without selection intent");
        assert_eq!(projection(&tree), before);
        assert!(!tree.node(node).unwrap().dirty_paint);
        assert!(!tree.node(node).unwrap().dirty_layout);
        assert!(!tree.node(root).unwrap().dirty_composition);
        let noop = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!noop.scene_built && !noop.visual_changed && !noop.needs_next_frame);
        assert!(Arc::ptr_eq(&active_fragment, &harness.local_fragment(owner).unwrap()));

        router.route_input_event(
            &mut tree,
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         Instant::now(),
                key_code:     KeyCode::Right,
                physical_key: PhysicalKeyCode::ArrowRight,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            },
            Some(root),
            &mut text,
            None,
            domains.primary_state_mut(),
            &mut bindings,
        );
        assert_eq!(bar(&tree, node).focus_index, 1);
        assert_eq!(sink.get(), None);
        assert!(!tree.node(node).unwrap().dirty_layout);
        let navigation = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(navigation.scene_built && !navigation.needs_next_frame);
        let target_fragment = harness.local_fragment(owner).unwrap();
        assert!(!Arc::ptr_eq(&active_fragment, &target_fragment));
        let settled = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!settled.scene_built && !settled.needs_next_frame);
        router.reset_continuous_frames_request();
        let before = projection(&tree);
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), None));
        assert_eq!(sink.get(), Some(TabId(2)));
        assert!(router.continuous_frames_requested());
        assert_eq!(projection(&tree), before);
        assert_eq!(bar(&tree, node).active_tab, Some(TabId(1)));
        assert!(!tree.node(node).unwrap().dirty_paint);
        assert!(!tree.node(node).unwrap().dirty_layout);
        assert!(!tree.node(root).unwrap().dirty_composition);
        router.reset_continuous_frames_request();
        let intent_only = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!intent_only.scene_built && !intent_only.visual_changed && !intent_only.needs_next_frame);
        assert!(Arc::ptr_eq(&target_fragment, &harness.local_fragment(owner).unwrap()));

        // Return to active content with a real pending external intent, then revisit the other target.
        for (key_code, physical_key, expected) in [(KeyCode::Left, PhysicalKeyCode::ArrowLeft, 0), (KeyCode::Right, PhysicalKeyCode::ArrowRight, 1)] {
            router.route_input_event(
                &mut tree,
                FusedInputEvent::KeyDown {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    key_code,
                    physical_key,
                    reservation: None,
                    modifiers: Modifiers::default(),
                    repeat: false,
                },
                Some(root),
                &mut text,
                None,
                domains.primary_state_mut(),
                &mut bindings,
            );
            assert_eq!(bar(&tree, node).focus_index, expected);
            assert!(!tree.node(node).unwrap().dirty_layout);
            let navigation = frame(&mut tree, &mut harness, &mut text, &domains);
            assert!(navigation.scene_built && !navigation.needs_next_frame);
            let settled = frame(&mut tree, &mut harness, &mut text, &domains);
            assert!(!settled.scene_built && !settled.needs_next_frame);
            router.reset_continuous_frames_request();
            if expected == 0 {
                let before = projection(&tree);
                assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), None));
                assert!(!router.continuous_frames_requested());
                assert_eq!(projection(&tree), before);
                assert_eq!(sink.take(), Some(TabId(2)));
                assert_eq!(sink.take(), None);
            } else {
                // Same identities/labels: observe callback eligibility, not replacement/layout policy.
                let mut unavailable = tabs;
                unavailable[1].2 = false;
                bar_mut(&mut tree, node).set_tabs(&unavailable);
                let before = projection(&tree);
                assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), None));
                assert_eq!(sink.take(), None);
                assert!(!router.continuous_frames_requested());
                assert_eq!(projection(&tree), before);
                bar_mut(&mut tree, node).set_tabs(&tabs);
            }
            assert_eq!(geometry(&tree), bounds);
            assert_eq!(hit(&tree), original_hit);
            assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
            assert!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
            assert!(!tree.node(node).unwrap().dirty_paint);
            assert!(!tree.node(node).unwrap().dirty_layout);
            assert!(!tree.node(root).unwrap().dirty_composition);
            assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
            assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
        }
        let final_owner = harness.local_fragment(owner).unwrap();
        let idle = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!idle.scene_built && !idle.visual_changed && !idle.needs_next_frame);
        assert!(Arc::ptr_eq(&final_owner, &harness.local_fragment(owner).unwrap()));
        assert!(!router.continuous_frames_requested());
        assert_eq!(sink.take(), None);
        assert_eq!(bar(&tree, node).active_tab, Some(TabId(1)));
    }
}
