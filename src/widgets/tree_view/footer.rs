// Retained fixed-vertical TreeView footer sharing the facade's core.
// INV-FOOTER-NO-SELECTION: no row selection owner.
// INV-FOOTER-NO-SCROLL: outside vertical body scrolling; scrollable separators
// still follow the horizontal link and pinned slots use their existing branch.
// INV-FOOTER-READONLY-STATE: Paint reads shared state; input is unhandled.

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
    widgets::tabular_view::column::ColumnScrollDomain,
};

use super::body::TreeViewCore;

const FOOTER_BACKGROUND_LAYER: u32 = 0;
const FOOTER_SEPARATOR_LAYER: u32 = 1;
const FOOTER_BORDER_LAYER: u32 = FOOTER_SEPARATOR_LAYER;
const FOOTER_INTERACTION_SEPARATOR_LAYER: u32 = 2;

/// Fixed-vertical footer part of the ordinary [`TreeView`](super::TreeView) composition.
///
/// Created through the facade's one-shot footer constructor and mounted by the
/// ordinary closed recipe. Shares its core, drawing the theme footer face, top
/// border and aligned column separators. Scrollable-column X follows the shared
/// horizontal link; pinned slots use the existing unscrolled branch.
///
/// The footer is hit-testable for ordinary delivery, but its event handler always
/// returns unhandled. The facade retains resize ownership; this part neither
/// interprets pointer Y nor arms a local resize fallback.
pub struct TreeViewFooter {
    id:   WidgetInternalId,
    core: Rc<RefCell<TreeViewCore>>,
}

impl TreeViewFooter {
    // The facade owns the one-shot guard; this private part shares only its core.
    pub(crate) fn new(core: Rc<RefCell<TreeViewCore>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            core,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_view_footer_layers_keep_chrome_above_background() {
        assert!(FOOTER_BACKGROUND_LAYER < FOOTER_SEPARATOR_LAYER);
        assert!(FOOTER_SEPARATOR_LAYER <= FOOTER_BORDER_LAYER);
        assert!(FOOTER_BORDER_LAYER < FOOTER_INTERACTION_SEPARATOR_LAYER);
    }
}

impl WidgetDowncast for TreeViewFooter {
    /// Borrows this concrete footer through the shared widget downcast interface.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Borrows this concrete footer mutably through the widget downcast interface.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TreeViewFooter {
    /// Returns the stable widget identity created with this footer.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Returns the supplied maximum allocation unchanged as render and content size.
    ///
    /// Performs no child measurement, finite-value fallback or independent viewport
    /// calculation.
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let size = Size::new(constraints.max_width, constraints.max_height);
        LayoutResult::new(size, size)
    }

    /// Paints the current theme footer face, top border and column separators.
    ///
    /// Skips painting when `rect.height <= 0.0`. Otherwise reads shared core/column
    /// geometry and the horizontal link, retaining existing pinned/scrollable X,
    /// snapping and normal-versus-hover/active layers. Row selection and shared state
    /// are not mutated by this painter.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if rect.height <= 0.0 {
            return;
        }

        let core = self.core.borrow();
        let theme = cx.theme;

        // Footer is a separate structural child; match ListView footer's local
        // paint ladder so clipped separators never share the background layer.
        if let Some(recipe) = theme.data_view_band_recipe() {
            cx.scene.push_gradient_rect(rect, 0.0, &recipe.footer, FOOTER_BACKGROUND_LAYER, None);
        } else {
            cx.scene.push_rect(rect, theme.colors.list.header_background, FOOTER_BACKGROUND_LAYER, None);
        }

        // Outside vertical body scrolling: scrollable slots follow the shared
        // horizontal link, while pinned slots retain their unscrolled X.
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());

        // Clip footer content.
        cx.scene.begin_clip(rect, None);

        let slots: Vec<_> = core.cms.hts().column_layout().header_slots().collect();
        let inter_column_slots = &slots[..slots.len().saturating_sub(1)];
        let sf = cx.scene.scale_factor();
        let snapped_x = snap_to_physical(rect.x, sf);

        // Normal separators, below the interaction-stroke pass.
        for slot in inter_column_slots {
            let is_active = core.active_resize_separator == Some(slot.column_id);
            let is_hovered = core.hovered_separator == Some(slot.column_id);
            if is_active || is_hovered {
                continue;
            }

            let visual_x = if slot.scroll_domain == ColumnScrollDomain::Scrollable {
                snapped_x + slot.x - scroll_x
            } else {
                snapped_x + slot.x
            };
            let sep_x = snap_to_physical(visual_x + slot.width - 1.0, sf);
            let sep_rect = RectF::new(sep_x, rect.y, 1.0, rect.height);
            cx.scene.push_rect(sep_rect, theme.colors.borders.default, FOOTER_SEPARATOR_LAYER, None);
        }

        // Footer top border.
        let border_rect = RectF::new(rect.x, rect.y, rect.width, 1.0);
        cx.scene.push_rect(border_rect, theme.colors.borders.default, FOOTER_BORDER_LAYER, None);

        // Hover/active strokes remain above the top border.
        for slot in inter_column_slots {
            let is_active = core.active_resize_separator == Some(slot.column_id);
            let is_hovered = core.hovered_separator == Some(slot.column_id);
            if !is_active && !is_hovered {
                continue;
            }

            let visual_x = if slot.scroll_domain == ColumnScrollDomain::Scrollable {
                snapped_x + slot.x - scroll_x
            } else {
                snapped_x + slot.x
            };
            let sep_x = snap_to_physical(visual_x + slot.width - 1.0, sf);
            let (sep_w, sep_color) = if is_active { (2.0, theme.colors.borders.focus) } else { (2.0, theme.colors.borders.default) };
            let sep_rect = RectF::new(sep_x, rect.y, sep_w, rect.height);
            cx.scene.push_rect(sep_rect, sep_color, FOOTER_INTERACTION_SEPARATOR_LAYER, None);
        }

        cx.scene.end_clip();
    }

    /// Returns `false` for every event and phase.
    ///
    /// Ordinary routing may continue to the parent TreeView; this handler performs
    /// no hover/arm fallback, pointer-Y expansion or local resize operation.
    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    /// Reports eligibility for ordinary hit-test delivery.
    ///
    /// Event handling remains unhandled; this flag grants no resize or capture authority.
    fn hit_testable(&self) -> bool {
        true
    }

    /// Returns the concrete `TreeViewFooter` name for widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "TreeViewFooter"
    }
}
