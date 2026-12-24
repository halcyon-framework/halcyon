// HAL-192/HAL-408: fixed vertical footer of the existing closed ListView.
// INV-FOOTER-STRUCTURAL: Retain the second child even at zero footer height.
// INV-FOOTER-NO-SELECTION: No footer-owned row selection.
// INV-FOOTER-NO-SCROLL: No independent scroll state; follow the shared X link.
// INV-FOOTER-NO-RESIZE-LOGIC: The facade owns resize input and state.
// INV-FOOTER-READONLY-STATE: Observe shared separator cues without mutation.

use std::{cell::RefCell, rc::Rc};

use crate::{
    core::{
        event::{Event, EventPhase},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
    widgets::tabular_view::{column::ColumnScrollDomain, data_adapter::DataSource},
};

use super::core::ListViewCore;

// Local logical hit allowance shared with the facade's separator path.
const SEPARATOR_HIT_HALF_WIDTH: f32 = 3.0;

/// Fixed vertical footer band sharing the ListView facade/body core.
///
/// The HAL-192/HAL-408 closed composition retains this as the second structural
/// child even when its configured height is zero. Construction alone mounts
/// and wires nothing.
///
/// Paint follows the shared horizontal offset in each column's scroll domain.
/// The footer observes separator/resize cues and yields input to the facade;
/// it does not own row selection, pointer capture or resize state.
pub struct ListViewFooter<S: DataSource> {
    id:   WidgetInternalId,
    core: Rc<RefCell<ListViewCore<S>>>,
}

impl<S: DataSource> ListViewFooter<S> {
    /// Creates a fresh footer identity sharing the supplied core.
    ///
    /// The caller supplies the same core as the owning facade/body. This method
    /// does not validate pairing, mount children or configure footer height.
    pub fn new(core: Rc<RefCell<ListViewCore<S>>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            core,
        }
    }

    // INV-RESIZE-EXCLUSIVE: Read hit geometry without arming resize.
    // Pinned X stays viewport-local; scrollable X adds the shared offset.
    fn is_in_separator_hit_zone(&self, local_x: f32) -> bool {
        let core = self.core.borrow();
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());
        // INV-SEPARATOR-PLACEMENT: Only between adjacent columns, not after last.
        let hts = core.cms.hts();
        let Some(layout) = hts.try_column_layout() else {
            return false;
        };

        let all_slots: Vec<_> = layout.header_slots().collect();
        for slot in &all_slots[..all_slots.len().saturating_sub(1)] {
            let sep_x = slot.x + slot.width - 1.0;
            let test_x = if slot.scroll_domain != ColumnScrollDomain::Scrollable {
                local_x // pinned (left or right): viewport-local
            } else {
                local_x + scroll_x // scrollable: viewport → content
            };
            if (test_x - sep_x).abs() <= SEPARATOR_HIT_HALF_WIDTH {
                return true;
            }
        }

        false
    }
}

impl<S: DataSource + 'static> WidgetDowncast for ListViewFooter<S> {
    /// Exposes this retained footer through immutable type erasure.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Exposes this retained footer through mutable type erasure.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl<S: DataSource + 'static> Widget for ListViewFooter<S> {
    /// Returns this footer's stable internal widget identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Returns the incoming maximum width/height as both allocation and content size.
    ///
    /// The facade supplies footer-band constraints. This callback adds no finite
    /// fallback, validation or child layout.
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let size = Size::new(constraints.max_width, constraints.max_height);
        LayoutResult::new(size, size)
    }

    /// Paints the fixed footer band when its height is positive.
    ///
    /// Uses the current gradient/background, pinned tint, domain-aware horizontal
    /// offset, separator cues and clips. Separator widths remain one or two logical
    /// units, with the current base-position snapping. Shared core state is read only.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if rect.height <= 0.0 {
            return;
        }

        let core = self.core.borrow();

        // Paint footer background.
        let bands = cx.theme.data_view_band_recipe();
        let tint_layer = u32::from(bands.is_some());
        let separator_layer = tint_layer + 1;

        if let Some(recipe) = &bands {
            cx.scene.push_gradient_rect(rect, 0.0, &recipe.footer, 0, None);
        } else {
            cx.scene.push_rect(rect, cx.theme.colors.list.header_background, 0, None);
        }

        // INV-PAINT-HSCROLL-1: Read scroll_x for footer alignment with body.
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());

        let sf = cx.scene.scale_factor();
        let base_x = snap_to_physical(rect.x, sf);

        // INV-SEP-Z-PRIORITY: Normal separators, then border, then active/hover cues.
        // INV-FOOTER-READONLY-STATE: Observe shared state throughout painting.
        // INV-RESIZE-VISUAL-CONSISTENCY: Keep domain-aware column alignment;
        // footer separator widths remain the existing logical units.

        // INV-PAINT-HSCROLL-2: Clip footer content to prevent overflow during scroll.
        cx.scene.begin_clip(rect, None);

        let pinned_width = core.cms.hts().column_layout().pinned_width();

        // Pinned background tint: color differentiation from scrollable columns.
        if pinned_width > 0.0 {
            let pinned_bg = RectF::new(rect.x, rect.y, pinned_width, rect.height);
            cx.scene.push_rect(pinned_bg, cx.theme.data_view_pinned_tint(), tint_layer, None);
        }

        // INV-SEPARATOR-PLACEMENT: Only between adjacent columns, not after last.
        let sep_slots: Vec<_> = core.cms.hts().column_layout().header_slots().collect();
        let inter_column_slots = &sep_slots[..sep_slots.len().saturating_sub(1)];

        // Boundary separator: last PinnedLeft slot = pinned_left→scrollable transition.
        let boundary_left_column_id = inter_column_slots
            .iter()
            .rev()
            .find(|s| s.scroll_domain == ColumnScrollDomain::PinnedLeft)
            .map(|s| s.column_id);
        // Boundary: last scrollable slot before PinnedRight = scrollable→pinned_right transition.
        let boundary_right_column_id = inter_column_slots
            .iter()
            .find(|s| s.scroll_domain == ColumnScrollDomain::PinnedRight)
            .and_then(|_| {
                inter_column_slots
                    .iter()
                    .rev()
                    .find(|s| s.scroll_domain == ColumnScrollDomain::Scrollable)
                    .map(|s| s.column_id)
            });

        // ---- Scrollable separators: clip to area right of pinned boundary ----
        {
            let scrollable_clip_x = base_x + pinned_width;
            let scrollable_clip_w = (rect.x + rect.width - scrollable_clip_x).max(0.0);
            let scrollable_clip = RectF::new(scrollable_clip_x, rect.y, scrollable_clip_w, rect.height);
            cx.scene.begin_clip(scrollable_clip, None);

            // Phase 1: Normal scrollable separators (below border).
            for slot in inter_column_slots.iter().filter(|s| s.scroll_domain == ColumnScrollDomain::Scrollable) {
                let is_active = core.active_resize_separator == Some(slot.column_id);
                let is_hovered = core.hovered_separator == Some(slot.column_id);
                if is_active || is_hovered {
                    continue;
                }

                let sep_x = snap_to_physical(base_x + slot.x + slot.width, sf) - 1.0 - scroll_x;
                let sep_rect = RectF::new(sep_x, rect.y, 1.0, rect.height);
                cx.scene.push_rect(sep_rect, cx.theme.colors.borders.default, separator_layer, None);
            }

            cx.scene.end_clip(); // End scrollable clip
        }

        // ---- Pinned separators: paint in pinned area (no scroll_x) ----
        for slot in inter_column_slots.iter().filter(|s| s.scroll_domain != ColumnScrollDomain::Scrollable) {
            let is_active = core.active_resize_separator == Some(slot.column_id);
            let is_hovered = core.hovered_separator == Some(slot.column_id);
            if is_active || is_hovered {
                continue;
            }

            let sep_x = snap_to_physical(base_x + slot.x + slot.width, sf) - 1.0;
            let is_boundary = boundary_left_column_id == Some(slot.column_id) || boundary_right_column_id == Some(slot.column_id);
            let sep_color = if is_boundary { cx.theme.colors.borders.strong } else { cx.theme.colors.borders.default };
            let sep_rect = RectF::new(sep_x, rect.y, 1.0, rect.height);
            cx.scene.push_rect(sep_rect, sep_color, separator_layer, None);
        }

        // Phase 2: Footer top border (above normal separators).
        let border_rect = RectF::new(rect.x, rect.y, rect.width, 1.0);
        cx.scene.push_rect(border_rect, cx.theme.colors.borders.default, separator_layer, None);
        if core.exterior_edges {
            cx.paint_list_view_fixed_side_edges(RectF::new(rect.x, border_rect.bottom(), rect.width, rect.height - border_rect.height), 1);
        }

        // Phase 3: Hovered/active separators (above border).
        // ---- Scrollable hovered/active: clip to scrollable area ----
        {
            let scrollable_clip_x = base_x + pinned_width;
            let scrollable_clip_w = (rect.x + rect.width - scrollable_clip_x).max(0.0);
            let scrollable_clip = RectF::new(scrollable_clip_x, rect.y, scrollable_clip_w, rect.height);
            cx.scene.begin_clip(scrollable_clip, None);

            for slot in inter_column_slots.iter().filter(|s| s.scroll_domain == ColumnScrollDomain::Scrollable) {
                let is_active = core.active_resize_separator == Some(slot.column_id);
                let is_hovered = core.hovered_separator == Some(slot.column_id);
                if !is_active && !is_hovered {
                    continue;
                }

                let sep_x = snap_to_physical(base_x + slot.x + slot.width, sf) - 1.0 - scroll_x;
                let (sep_width, sep_color) = if is_active {
                    (2.0, cx.theme.colors.borders.focus)
                } else {
                    (2.0, cx.theme.colors.borders.default)
                };
                let sep_rect = RectF::new(sep_x, rect.y, sep_width, rect.height);
                cx.scene.push_rect(sep_rect, sep_color, separator_layer + 1, None);
            }

            cx.scene.end_clip();
        }

        // ---- Pinned hovered/active: paint in pinned area ----
        for slot in inter_column_slots.iter().filter(|s| s.scroll_domain != ColumnScrollDomain::Scrollable) {
            let is_active = core.active_resize_separator == Some(slot.column_id);
            let is_hovered = core.hovered_separator == Some(slot.column_id);
            if !is_active && !is_hovered {
                continue;
            }

            let sep_x = snap_to_physical(base_x + slot.x + slot.width, sf) - 1.0;
            let (sep_width, sep_color) = if is_active {
                (2.0, cx.theme.colors.borders.focus)
            } else {
                (2.0, cx.theme.colors.borders.default)
            };
            let sep_rect = RectF::new(sep_x, rect.y, sep_width, rect.height);
            cx.scene.push_rect(sep_rect, sep_color, separator_layer + 1, None);
        }

        cx.scene.end_clip();
    }

    /// Yields every event to the existing parent routing path.
    ///
    /// For Target pointer input, reads the current rectangle, resize cue and
    /// separator hit zone before returning `false`. Other phases/events also return
    /// `false`. It changes no selection, capture or resize state.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // INV-FOOTER-NO-RESIZE-LOGIC: Read current hit/resize facts on Target,
        // then leave handling to the facade through ordinary parent routing.
        if let Event::Pointer(pe) = event {
            // Other phases also yield without any footer-owned effect.
            if phase != EventPhase::Target {
                return false;
            }

            let Some(rect) = cx.widget_global_rect() else {
                return false;
            };

            // INV-RESIZE-EXCLUSIVE: No local interaction while resize is active.
            if self.core.borrow().active_resize_separator.is_some() {
                return false;
            }

            // Check separator hit zone.
            let local_x = pe.global_pos.0 - rect.x;

            if self.is_in_separator_hit_zone(local_x) {
                // In separator zone: return false to bubble to ListView for resize arming.
                return false;
            }

            // Outside separator: no footer-specific behavior.
            // Return false to allow bubbling.
            false
        } else {
            false
        }
    }

    /// Allows ordinary hit targeting so pointer events can bubble to the facade.
    fn hit_testable(&self) -> bool {
        true
    }

    /// Returns `"ListViewFooter"` for widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "ListViewFooter"
    }
}
