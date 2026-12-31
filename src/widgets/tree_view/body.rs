// Retained row content for the ordinary TreeView/ScrollArea composition.
// One shared core/CMS/HTS supplies topology, selection, cells and editor sessions.
// PM017 row producers use viewport-relative Y; horizontal translation remains
// with the ordinary scene path. The facade applies queued topology intents.

use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    core::{
        event::{Event, EventPhase, PointerButton, PointerEvent, PointerEventKind, PointerId},
        icon::IconId,
        layout::{Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        ordered_selection::{OrderedSelectionAction, OrderedSelectionState, reduce_ordered_selection},
        paint::LAYER_CONTENT,
        widget::{EventContext, LayoutContext, PaintContext, ScrollSyncInvalidation, Widget},
        widget_tree::WidgetKey,
    },
    engines::{
        cell_mechanics::CellMechanicsSubstrate,
        cell_source::{CellSource, EditExitReason},
        hierarchical::{FixedWindowStamp, VisibleRow},
        row_topology::TopologyEngine,
    },
};

use super::tree_view::SEPARATOR_HIT_HALF_WIDTH;
use crate::{
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::{
        disclosure_toggle::DisclosureToggle,
        tabular_view::{
            column::ColumnId,
            row::{RowId, RowProjection},
            tree_paint::{self, TreeRenderData},
        },
    },
};

// Tree indentation per depth level in the existing logical geometry.
pub(super) const TREE_INDENT_STEP: f32 = 20.0;

// Reserved width for the disclosure control zone.
pub(super) const TREE_CONTROL_WIDTH: f32 = 16.0;

fn tree_icon_size(row_height: f32) -> f32 {
    (row_height * 0.7).floor().clamp(12.0, 18.0)
}

/// The hierarchy title and depth-zero values share the reserved body label lane.
pub(super) fn tree_label_inset(row_height: f32, indent_step: f32) -> f32 {
    indent_step + tree_icon_size(row_height) + 3.0
}

// Existing logical guide-stroke width.
const GUIDE_LINE_WIDTH: f32 = 1.0;

#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TreeViewRealizedCellProbeEntry {
    pub row_id:        u64,
    pub column_id:     ColumnId,
    pub rect:          RectF,
    pub content_state: Option<String>,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TreeViewRealizedRowProbeEntry {
    pub row_id:       u64,
    pub data_index:   usize,
    pub visual_index: usize,
    pub rect:         RectF,
    pub cells:        Vec<TreeViewRealizedCellProbeEntry>,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TreeViewVisibleProjectionProbeEntry {
    pub node_id:      u64,
    pub data_index:   usize,
    pub visual_index: usize,
    pub depth:        u32,
    pub expanded:     bool,
    pub has_children: bool,
    pub guide_mask:   u64,
    pub stem_down:    bool,
    pub label:        String,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TreeViewDisclosureHitZoneProbeEntry {
    pub node_id: u64,
    pub rect:    RectF,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TreeViewIndentationGeometryProbeEntry {
    pub node_id:          u64,
    pub depth:            u32,
    pub indent_x:         f32,
    pub control_rect:     Option<RectF>,
    pub tree_column_clip: Option<RectF>,
}

// Shared facade/body state; topology, cell mechanics and interaction keep their existing owners.

// INV-337-M1 / INV-TV-1: body events enqueue stable-ID topology intents.
// The facade's existing Update batch applies them through HTS before Layout.
pub(crate) enum TreeTopologyIntent {
    Toggle { node_id: u64 },
    Expand { node_id: u64 },
    Collapse { node_id: u64 },
    ExpandSubtree { node_id: u64 },
    CollapseSubtree { node_id: u64 },
}

// HAL371 lineage for one original routed press: pointer, leaf, topology version and body.
#[derive(Clone, Copy)]
pub(super) struct ActivationPress {
    pub(super) pointer:           PointerId,
    pub(super) node_id:           u64,
    pub(super) topology_revision: u64,
    pub(super) body:              TreeWidgetId,
}

pub(super) struct BoolProposal {
    epoch:  u64,
    row:    u64,
    column: ColumnId,
    value:  bool,
    lease:  std::rc::Weak<()>,
}

pub(crate) struct TreeViewCore {
    pub(super) node_checks:         super::node_checks::NodeChecks,
    pub(super) activation_callback: Option<Box<dyn FnMut(u64)>>,
    pub(super) activation_press:    Option<ActivationPress>,
    pub(crate) cms:                 CellMechanicsSubstrate,
    pub(crate) tree_column_id:      Option<ColumnId>,
    pub(crate) column_titles:       HashMap<ColumnId, String>,

    // Stable node-key selection plus its existing drag, hover and resize projection.
    pub(crate) selection:               OrderedSelectionState<u64>,
    pub(crate) selection_drag_anchor:   Option<u64>,
    pub(crate) selection_drag_active:   bool,
    pub(crate) selection_drag_last:     Option<u64>,
    pub(crate) hovered_separator:       Option<ColumnId>,
    pub(crate) active_resize_separator: Option<ColumnId>,
    pub(crate) hovered_node:            Option<u64>,

    // Shared scroll/focus/reveal coordination; input records body identity only when absent.
    pub(crate) horizontal_scroll_link:   Option<crate::core::scroll_container::HorizontalScrollLink>,
    pub(crate) horizontal_scroll_freeze: Option<Rc<Cell<bool>>>,
    pub(crate) focused:                  bool,
    pub(crate) body_widget_id:           Option<TreeWidgetId>,
    pub(super) requested_scroll_y:       Option<f32>,
    pub(crate) scale_factor:             f32,
    pub(super) indent_step:              f32,
    pub(super) layout_configuration:     u64,

    // The factory is stored only. CellSource supplies realized reads and edit commits;
    // queued topology data is drained by the facade, not by Paint.
    pub(crate) row_widget_factory:     Option<Box<dyn Fn(RowId) -> Box<dyn crate::core::widget::Widget>>>,
    pub(crate) cell_source:            Option<Rc<RefCell<dyn CellSource>>>,
    pub(crate) topology_intents:       Vec<TreeTopologyIntent>,
    pub(super) bool_proposals:         Vec<BoolProposal>,
    pub(super) bool_source_epoch:      u64,
    pub(super) bool_reset:             bool,
    pub(super) bool_refresh_requested: bool,
}

impl TreeViewCore {
    // Delivery uses the original source epoch and mount lease, then current
    // membership, slot ordinal and source facts. No visible-index rebinding.
    fn settle_bool_proposals(&mut self, visible: &[VisibleRow], minimum_size: f32) {
        use crate::engines::cell_source::{PermissionAction, PermissionQuery, PermissionResult, PropertyValue};
        for proposal in std::mem::take(&mut self.bool_proposals) {
            if proposal.epoch != self.bool_source_epoch
                || proposal.lease.upgrade().is_none()
                || self.tree_column_id == Some(proposal.column)
                || !visible.iter().any(|row| row.node_id == proposal.row)
            {
                continue;
            }

            let allocation = self
                .cms
                .hts()
                .column_layout()
                .body_slots()
                .enumerate()
                .find(|(_, slot)| slot.column_id == proposal.column)
                .map(|(ordinal, slot)| (ordinal, slot.width));
            let Some((ordinal, width)) = allocation else { continue };
            if width - 1.0 < minimum_size || self.cms.hts().row_height() < minimum_size {
                continue;
            }

            let Some(source) = self.cell_source.as_ref() else { continue };
            let mut source = source.borrow_mut();
            let Some(cell) = source.cell(proposal.row, proposal.column) else { continue };
            let PropertyValue::Bool(current) = cell.value else { continue };
            if !cell.editable
                || current == proposal.value
                || !matches!(
                    source.permission_check(PermissionQuery {
                        row_id:       proposal.row,
                        column_index: Some(ordinal),
                        action:       PermissionAction::Edit,
                    }),
                    PermissionResult::Permit
                )
            {
                continue;
            }

            let candidate = PropertyValue::Bool(proposal.value);
            if source.validate(proposal.row, proposal.column, &candidate).is_ok() {
                source.commit_cell(proposal.row, proposal.column, candidate);
            }
        }
    }
}

// Take the callback out before invoking consumer code; qualification borrows
// must already have ended. Restore it only if the callback slot is still empty.
pub(super) fn emit_activation(core: &Rc<RefCell<TreeViewCore>>, node_id: u64) -> bool {
    let callback = core.borrow_mut().activation_callback.take();

    let Some(mut callback) = callback else {
        return false;
    };

    callback(node_id);
    core.borrow_mut().activation_callback.get_or_insert(callback);
    true
}

// INV-TV-3 / INV-TV-6: direct projection lookups at visible-vector indices,
// never physical source-row lookup or another topology traversal.

impl TreeRenderData for Vec<VisibleRow> {
    /// Copies the realized row's depth at visible-vector index `row_index`.
    ///
    /// # Panics
    /// Panics if `row_index` is outside this vector.
    fn depth(&self, row_index: usize) -> u32 {
        self[row_index].depth
    }

    /// Copies the realized row's stored child-presence flag at visible-vector index
    /// `row_index`.
    ///
    /// # Panics
    /// Panics if `row_index` is outside this vector.
    fn has_children(&self, row_index: usize) -> bool {
        self[row_index].has_children
    }

    /// Copies the realized row's stored guide mask at visible-vector index `row_index`.
    ///
    /// Performs no topology lookup; the bit meanings remain the trait's contract.
    ///
    /// # Panics
    /// Panics if `row_index` is outside this vector.
    fn guide_mask(&self, row_index: usize) -> u64 {
        self[row_index].guide_mask
    }

    /// Copies the realized row's stored stem-continuation flag at visible-vector
    /// index `row_index`, without recomputing expansion or topology.
    ///
    /// # Panics
    /// Panics if `row_index` is outside this vector.
    fn stem_down(&self, row_index: usize) -> bool {
        self[row_index].stem_down
    }
}

/// Retained row-content part of the ordinary [`TreeView`](super::TreeView) composition.
///
/// Obtained through the facade's part constructor and mounted/wired by ordinary
/// closed composition. Shares the same core/CMS/HTS as the facade; it does not
/// construct another topology, selection or scroll authority.
///
/// Layout caches the current visible projection, realizes cell values and invokes
/// the existing CMS editor/session and disclosure-child paths. Paint consumes
/// those projections and prepared editor edges. Row paint/hit arithmetic uses
/// the existing viewport-relative boundaries, with content-owned vertical
/// translation and ordinary scene-owned horizontal translation.
///
/// Body input retains its actual selection, capture and HAL371 leaf-press
/// qualification. Activation supplies only a stable ID for deferred consumer
/// revalidation; it does not execute application domain work.
pub struct TreeViewBody {
    id:   WidgetInternalId,
    core: Rc<RefCell<TreeViewCore>>,

    // Last Layout window, cached hit geometry and scroll-reuse stamp.
    // Topology version tracks structural changes; HTS revision also counts viewport work.
    visible_rows:              Vec<VisibleRow>,
    fixed_window:              Option<(u64, FixedWindowStamp)>,
    visible_topology_revision: u64,
    first_sorted:              usize,
    viewport_height:           f32,
    // Scroll-domain extent uses the existing narrowing; Paint backgrounds use visible rows.
    content_height:            f32,

    // INV-UI-IDENTITY-STABLE: retain actual disclosure nodes and their current child clip.
    disclosure_nodes:  HashMap<u64, crate::core::widget_tree::NodeId>,
    node_check_nodes:  HashMap<u64, super::node_checks::NodeCheckMount>,
    node_check_inset:  f32,
    tree_col_clip:     Option<RectF>,
    // Debug-only bounded metadata counter (INV-TV-3).
    #[cfg(debug_assertions)]
    paint_query_count: std::cell::Cell<usize>,
}

impl TreeViewBody {
    // Share the facade core; only the body-local window and child bookkeeping start empty.
    pub(crate) fn new(core: Rc<RefCell<TreeViewCore>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            core,
            visible_rows: Vec::new(),
            fixed_window: None,
            visible_topology_revision: 0,
            first_sorted: 0,
            viewport_height: 0.0,
            content_height: 0.0,
            disclosure_nodes: HashMap::new(),
            node_check_nodes: HashMap::new(),
            node_check_inset: 0.0,
            tree_col_clip: None,
            #[cfg(debug_assertions)]
            paint_query_count: std::cell::Cell::new(0),
        }
    }

    // Viewport-local Y to the cached visible-vector index. Keep the content-index
    // conversion in f64 (SPEC-PM-017 R1b / INV-PM-017-3).
    fn hit_test_row(&self, local_y: f32) -> Option<usize> {
        let core = self.core.borrow();
        let row_height = core.cms.hts().row_height();
        let scroll_offset = core.cms.hts().scroll_offset();
        drop(core);

        if row_height <= 0.0 || local_y < 0.0 || local_y >= self.viewport_height {
            return None;
        }

        let content_y = local_y as f64 + scroll_offset;
        let sorted_index = (content_y / row_height as f64).floor() as usize;

        if sorted_index < self.first_sorted {
            return None;
        }

        let vi = sorted_index - self.first_sorted;
        if vi < self.visible_rows.len() { Some(vi) } else { None }
    }

    // Existing viewport-X separator exclusion leaves row input unhandled for ordinary bubbling.
    fn is_on_separator(&self, local_x: f32) -> bool {
        let core = self.core.borrow();
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());
        let hts = core.cms.hts();
        let Some(layout) = hts.try_column_layout() else {
            return false;
        };

        let slots: Vec<_> = layout.header_slots().collect();
        drop(hts);
        drop(core);

        if slots.len() <= 1 {
            return false;
        }

        let geometry_x = local_x + scroll_x;
        slots[..slots.len() - 1]
            .iter()
            .any(|slot| (geometry_x - (slot.x + slot.width - 1.0)).abs() <= SEPARATOR_HIT_HALF_WIDTH)
    }

    fn activation_leaf_at(&self, cx: &EventContext, event: &PointerEvent) -> Option<u64> {
        let rect = cx.widget_global_rect()?;
        let x = event.global_pos.0 - rect.x;
        let y = event.global_pos.1 - rect.y;

        if !(x >= 0.0 && x < rect.width && y >= 0.0 && y < self.viewport_height) || self.is_on_separator(x) {
            return None;
        }

        let row = &self.visible_rows[self.hit_test_row(y)?];
        let core = self.core.borrow();
        let hts = core.cms.hts();
        let topology = hts.topology();

        if row.has_children
            || topology.is_topology_dirty()
            || topology.topology_version() != self.visible_topology_revision
            || topology.index_for_id(row.node_id) != Some(row.row_index)
        {
            return None;
        }

        Some(row.node_id)
    }

    // Qualify or retire only the original pointer/body/node/topology press and its capture.
    fn handle_activation_press(&mut self, cx: &mut EventContext, event: &PointerEvent) -> bool {
        let Some(press) = self.core.borrow().activation_press else {
            return false;
        };

        let plain = !event.modifiers.shift && !event.modifiers.ctrl && !event.modifiers.alt && !event.modifiers.meta;
        let same_row = press.pointer == event.id
            && press.body == cx.widget_id
            && self.activation_leaf_at(cx, event) == Some(press.node_id)
            && self.core.borrow().cms.hts().topology().topology_version() == press.topology_revision;
        let up = event.kind == PointerEventKind::Up;
        let invalid = !cx.has_pointer_capture()
            || !plain
            || !same_row
            || matches!(
                event.kind,
                PointerEventKind::Down
                    | PointerEventKind::DoubleClick
                    | PointerEventKind::TripleClick
                    | PointerEventKind::DragStart
                    | PointerEventKind::Scroll { .. }
            );

        if up || invalid {
            self.core.borrow_mut().activation_press = None;

            if cx.has_pointer_capture() && press.body == cx.widget_id {
                cx.release_pointer();
            }

            if up && !invalid && event.button == Some(PointerButton::Primary) {
                emit_activation(&self.core, press.node_id);
            }

            // Only these terminal/down/drag kinds stop further body processing.
            return matches!(
                event.kind,
                PointerEventKind::Up | PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick | PointerEventKind::DragStart
            );
        }
        // An unconsumed event can continue through the existing hover/edit paths;
        // multi-click metadata alone never emits another activation.
        false
    }

    // Arm an unmodified primary leaf only when the callback exists and no press is retained.
    fn arm_activation_press(&self, cx: &mut EventContext, event: &PointerEvent) -> bool {
        if event.button != Some(PointerButton::Primary) || event.modifiers.shift || event.modifiers.ctrl || event.modifiers.alt || event.modifiers.meta {
            return false;
        }

        let Some(node_id) = self.activation_leaf_at(cx, event) else {
            return false;
        };

        let mut core = self.core.borrow_mut();

        if core.activation_callback.is_none() || core.activation_press.is_some() {
            return false;
        }

        let topology_revision = core.cms.hts().topology().topology_version();
        core.activation_press = Some(ActivationPress {
            pointer: event.id,
            node_id,
            topology_revision,
            body: cx.widget_id,
        });

        cx.capture_pointer(PointerButton::Primary);
        true
    }

    #[cfg(test)]
    pub(crate) fn test_realized_row_probe_entries(&self) -> Vec<TreeViewRealizedRowProbeEntry> {
        let core = self.core.borrow();
        let row_height = core.cms.hts().row_height();
        let scroll_y = core.cms.hts().scroll_offset();
        let total_width = core.cms.hts().column_layout().total_width();
        let tree_col_id = core.tree_column_id;
        let slots: Vec<_> = core.cms.hts().column_layout().body_slots().collect();

        self.visible_rows
            .iter()
            .enumerate()
            .map(|(visual_index, row)| {
                let y = ((self.first_sorted + visual_index) as f64 * row_height as f64 - scroll_y) as f32;
                let cells = slots
                    .iter()
                    .map(|slot| {
                        let content_state = if tree_col_id == Some(slot.column_id) {
                            Some(row.label.clone())
                        } else {
                            core.cms.realized_cell_value(row.node_id, slot.column_id).map(|cell| cell.value.display_text())
                        };
                        TreeViewRealizedCellProbeEntry {
                            row_id: row.node_id,
                            column_id: slot.column_id,
                            rect: RectF::new(slot.x, y, slot.width, row_height),
                            content_state,
                        }
                    })
                    .collect();

                TreeViewRealizedRowProbeEntry {
                    row_id: row.node_id,
                    data_index: row.row_index,
                    visual_index,
                    rect: RectF::new(0.0, y, total_width, row_height),
                    cells,
                }
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn test_visible_projection_probe_entries(&self) -> Vec<TreeViewVisibleProjectionProbeEntry> {
        self.visible_rows
            .iter()
            .enumerate()
            .map(|(visual_index, row)| TreeViewVisibleProjectionProbeEntry {
                node_id: row.node_id,
                data_index: row.row_index,
                visual_index,
                depth: row.depth,
                expanded: row.expanded,
                has_children: row.has_children,
                guide_mask: row.guide_mask,
                stem_down: row.stem_down,
                label: row.label.clone(),
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn test_disclosure_hit_zone_probe_entries(&self) -> Vec<TreeViewDisclosureHitZoneProbeEntry> {
        self.test_disclosure_geometry()
            .into_iter()
            .filter_map(|(row, control_rect)| control_rect.map(|rect| TreeViewDisclosureHitZoneProbeEntry { node_id: row.node_id, rect }))
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn test_indentation_geometry_probe_entries(&self) -> Vec<TreeViewIndentationGeometryProbeEntry> {
        let indent_step = self.core.borrow().indent_step;
        let tree_column_clip = self.tree_col_clip;
        self.test_disclosure_geometry()
            .into_iter()
            .map(|(row, control_rect)| TreeViewIndentationGeometryProbeEntry {
                node_id: row.node_id,
                depth: row.depth,
                indent_x: row.depth as f32 * indent_step,
                control_rect,
                tree_column_clip,
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn test_set_hovered_node(&self, hovered_node: Option<u64>) {
        self.core.borrow_mut().hovered_node = hovered_node;
    }

    #[cfg(test)]
    pub(crate) fn test_hovered_node(&self) -> Option<u64> {
        self.core.borrow().hovered_node
    }

    #[cfg(test)]
    fn test_disclosure_geometry(&self) -> Vec<(VisibleRow, Option<RectF>)> {
        let core = self.core.borrow();
        let Some(tree_col_id) = core.tree_column_id else {
            return self.visible_rows.iter().cloned().map(|row| (row, None)).collect();
        };
        let row_height = core.cms.hts().row_height();
        let scroll_y = core.cms.hts().scroll_offset();
        let indent_step = core.indent_step;
        let slots: Vec<_> = core.cms.hts().column_layout().body_slots().collect();
        let Some(tree_slot) = slots.iter().find(|slot| slot.column_id == tree_col_id) else {
            return self.visible_rows.iter().cloned().map(|row| (row, None)).collect();
        };
        let effective_right = tree_slot.x + tree_slot.width - 1.0;

        self.visible_rows
            .iter()
            .enumerate()
            .map(|(visual_index, row)| {
                let indent = row.depth as f32 * indent_step;
                let bx = tree_slot.x + self.node_check_inset + indent + (indent_step - TREE_CONTROL_WIDTH) * 0.5;
                let by = ((self.first_sorted + visual_index) as f64 * row_height as f64 - scroll_y) as f32;
                let control_rect =
                    (row.has_children && bx + TREE_CONTROL_WIDTH <= effective_right).then_some(RectF::new(bx, by, TREE_CONTROL_WIDTH, row_height));
                (row.clone(), control_rect)
            })
            .collect()
    }
}

impl Widget for TreeViewBody {
    fn update(&mut self, _dt: f32, cx: &mut crate::core::widget::UpdateContext) {
        if self.core.borrow().bool_refresh_requested || self.core.borrow().node_checks.dirty {
            cx.invalidate_layout();
        }
    }

    /// Lays out the current HTS window and the body's existing editor/disclosure children.
    ///
    /// Publishes viewport height and obtains visible rows/count/first index together.
    /// Caches topology version and computes content extent with the existing f64
    /// product and boundary narrowing. Drains editor exits before realizing values:
    /// Commit/CommitAndAdvance write through the current CellSource; other exits
    /// discard, and a drained outcome ends the session.
    ///
    /// Invokes CMS-owned session reconciliation, then allocates visible parent
    /// DisclosureToggle children keyed by stable node ID. Only controls fitting the
    /// tree-column boundary are retained. Current qualified CellIntegrated editor
    /// allocation can extend the child clip using the same real mount and visible row.
    ///
    /// Returns viewport allocation and content extent. Fixed-window reuse is retained
    /// only under the existing finite/positive, childless, source/session-free and
    /// configuration/stamp qualifications; it is not unconditional paint-only scrolling.
    ///
    /// # Panics
    /// Panics if Layout has no current body node. Ordinary composition supplies it.
    /// An absent resolved hierarchy slot admits no disclosure or node-check controls.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[crate::core::widget_tree::NodeId]) -> LayoutResult {
        let available_width = constraints.max_width;
        let available_height = constraints.max_height;
        // A fresh Layout discards the prior scroll-reuse candidate.
        self.fixed_window = None;

        let mut core = self.core.borrow_mut();
        core.reconcile_node_checks();
        core.node_checks.size = cx.theme.geometry.checkbox.size;
        core.cms.hts_mut().set_viewport_height(available_height);

        // PM017/PM009: one HTS call supplies rows, count and the first sorted index;
        // subsequent producers retain the authoritative f64 scroll offset.
        let (visible, total_count, engine_first) = core.cms.hts_mut().visible_rows_with_total();
        let row_height = core.cms.hts().row_height();
        let indent_step = core.indent_step;
        let content_width = core.cms.hts().column_layout().total_width();
        // SPEC-PM-017 R1b: f64 scroll for viewport-relative child geometry.
        let scroll_y = core.cms.hts().scroll_offset();
        let topology_revision = core.cms.hts().topology().topology_version();
        drop(core);

        self.visible_rows = visible;
        self.visible_topology_revision = topology_revision;
        self.first_sorted = engine_first;
        self.viewport_height = available_height;
        // Compute the extent in f64, then narrow at the existing f32 scroll-domain boundary.
        // SPEC-HAL-131B FORBID-VIRT-1 derives this extent from the full projected row count and height.
        let content_height = (total_count as f64 * row_height as f64) as f32;
        self.content_height = content_height;

        let self_node_id = cx.current_node().expect("TreeViewBody must have current_node during layout");
        // A measure pass is not the final viewport and cannot retire a binding
        // or consume its pending input. Confirmed empty topology is conclusive.
        let admitted_bool_window = available_width.is_finite() && available_width > 0.0 && available_height.is_finite() && available_height > 0.0;
        {
            let mut core = self.core.borrow_mut();
            if std::mem::take(&mut core.bool_reset) || total_count == 0 {
                core.cms.retire_always_mounted_editors(cx.tree);
            }

            if admitted_bool_window || total_count == 0 {
                core.settle_bool_proposals(&self.visible_rows, cx.theme.geometry.checkbox.size);
                core.bool_refresh_requested = false;
            }
        }

        // Apply current editor outcomes before value realization: only Commit or
        // CommitAndAdvance reaches CellSource; every drained batch ends the session.
        let outcomes = self.core.borrow_mut().cms.drain_edit_outcomes();

        if !outcomes.is_empty() {
            let source = self.core.borrow().cell_source.clone();
            for outcome in outcomes {
                if matches!(outcome.reason, EditExitReason::Commit | EditExitReason::CommitAndAdvance { .. }) {
                    if let (Some(source), Some(value)) = (source.as_ref(), outcome.value) {
                        source.borrow_mut().commit_cell(outcome.row, outcome.col, value);
                    }
                }
            }

            self.core.borrow_mut().cms.set_edit_session(None);
        }

        // Realize visible values before editor reconciliation. Paint reads this cache,
        // rather than querying the source for every drawn cell.
        self.core.borrow_mut().cms.realize_cell_values(&self.visible_rows);

        // Existing retained child reconciliation (INV-UI-IDENTITY-STABLE).
        // CMS owns the actual edit-session mount/lifetime and reads the realized
        // initial value. Preserve this existing reconciliation call and its readiness.
        self.core.borrow_mut().cms.reconcile_edit_session_owned(cx, self_node_id, &self.visible_rows);

        // Only this admitted embedding supplies viewport-relative row geometry.
        // Noneditable projections and the hierarchy column retain their painters.
        if admitted_bool_window {
            use crate::engines::cell_source::{PermissionAction, PermissionQuery, PermissionResult};
            let mut core = self.core.borrow_mut();
            let tree_column = core.tree_column_id;
            let source = core.cell_source.clone();
            let epoch = core.bool_source_epoch;
            let weak = Rc::downgrade(&self.core);
            let slots: Vec<_> = core.cms.hts().column_layout().body_slots().map(|slot| (slot.x, slot.width)).collect();
            let size = cx.theme.geometry.checkbox.size;
            let first = self.first_sorted;
            core.cms.reconcile_qualified_bool_editors(
                cx,
                self_node_id,
                &self.visible_rows,
                |vi, row, column, ordinal, cell| {
                    if tree_column == Some(column) || !cell.editable {
                        return None;
                    }
                    let (x, width) = *slots.get(ordinal)?;
                    let y = ((first + vi) as f64 * row_height as f64 - scroll_y) as f32;
                    let rect = RectF::new(x, y, (width - 1.0).max(0.0), row_height);
                    if rect.width < size || rect.height < size || available_height <= 0.0 || rect.bottom() <= 0.0 || rect.y >= available_height {
                        return None;
                    }
                    let enabled = source.as_ref().is_some_and(|source| {
                        matches!(
                            source.borrow().permission_check(PermissionQuery {
                                row_id:       row,
                                column_index: Some(ordinal),
                                action:       PermissionAction::Edit,
                            }),
                            PermissionResult::Permit
                        )
                    });
                    Some((enabled, Some(rect)))
                },
                move |row, column, value, lease| {
                    if let Some(core) = weak.upgrade() {
                        let mut core = core.borrow_mut();
                        core.bool_proposals.push(BoolProposal {
                            epoch,
                            row,
                            column,
                            value,
                            lease,
                        });
                        core.bool_refresh_requested = true;
                    }
                },
            );
        }

        // Resolve current tree-column allocation before reconciling disclosure children.
        let tree_slot = {
            let core = self.core.borrow();
            let hts = core.cms.hts();
            core.tree_column_id.and_then(|id| {
                hts.column_layout()
                    .body_slots()
                    .find(|slot| slot.column_id == id)
                    .map(|slot| (slot.x, slot.width))
            })
        };

        if let Some((tree_slot_x, tree_slot_width)) = tree_slot {
            let effective_right = tree_slot_x + tree_slot_width - 1.0;
            self.node_check_inset = if admitted_bool_window { self.core.borrow().node_check_inset(tree_slot_width) } else { 0.0 };

            // Child clipping uses content-space X and viewport-space Y here.
            // Vertical producer translation is already applied; the ordinary scene
            // retains horizontal translation. Start with the tree-column boundary.
            let clip_w = (effective_right - tree_slot_x).max(0.0);
            self.tree_col_clip = Some(RectF::new(tree_slot_x, 0.0, clip_w, available_height));

            // Retain visible parent controls only when their right edge fits the
            // same effective tree-column boundary used for painting.
            let eligible_ids: HashSet<u64> = self
                .visible_rows
                .iter()
                .filter(|vr| vr.has_children)
                .filter(|vr| {
                    let indent = vr.depth as f32 * indent_step;
                    let bx = tree_slot_x + self.node_check_inset + indent + (indent_step - TREE_CONTROL_WIDTH) * 0.5;
                    bx + TREE_CONTROL_WIDTH <= effective_right
                })
                .map(|vr| vr.node_id)
                .collect();

            // Remove stale disclosure nodes (INV-CHILD-BOUNDED).
            let stale: Vec<u64> = self.disclosure_nodes.keys().filter(|id| !eligible_ids.contains(id)).copied().collect();
            for id in stale {
                if let Some(child_node) = self.disclosure_nodes.remove(&id) {
                    cx.tree.remove_node(child_node);
                }
            }

            let disclosure_constraints = Constraints::tight(Size::new(TREE_CONTROL_WIDTH, row_height));

            for (i, vr) in self.visible_rows.iter().enumerate() {
                if !eligible_ids.contains(&vr.node_id) {
                    continue;
                }

                // SPEC-HAL-131B FORBID-VIRT-5 keys disclosure residency by node identity in the projected order.
                let node_id = vr.node_id;

                let child_node = if let Some(&existing) = self.disclosure_nodes.get(&node_id) {
                    // Sync expanded state from HTS projection.
                    if let Some(n) = cx.tree.node_mut(existing) {
                        if let Some(dt) = n.widget.as_any_mut().downcast_mut::<DisclosureToggle>() {
                            dt.set_expanded(vr.expanded);
                        }
                    }
                    existing
                } else {
                    // A new disclosure queues its stable-ID Toggle; facade Update
                    // applies the existing funnel before Layout (INV-337-M1).
                    let core_rc = self.core.clone();
                    let dt = DisclosureToggle::new(vr.expanded).on_toggle(move || {
                        core_rc.borrow_mut().topology_intents.push(TreeTopologyIntent::Toggle { node_id });
                    });
                    // Existing even-tagged disclosure keys (node_id << 1) stay
                    // disjoint from the CMS editor pool's odd-tagged keys.
                    let key = Some(WidgetKey::U64(node_id << 1));
                    // SPEC-HAL-158 INV-TREE-2 (draft) registers a new disclosure before child layout.
                    let child = cx.tree.add_child(self_node_id, Box::new(dt), key, 0);
                    self.disclosure_nodes.insert(node_id, child);
                    child
                };

                // SPEC-HAL-158 INV-TREE-4 (draft) assigns this disclosure's layout to its parent once in this pass.
                cx.layout_child(child_node, disclosure_constraints);

                // PM017: one f64 product/subtraction produces viewport-relative Y
                // for this actual child allocation and its ordinary hit geometry.
                let indent = vr.depth as f32 * indent_step;
                let bx = tree_slot_x + self.node_check_inset + indent + (indent_step - TREE_CONTROL_WIDTH) * 0.5;
                let by = ((self.first_sorted + i) as f64 * row_height as f64 - scroll_y) as f32;
                cx.set_child_rect(child_node, RectF::new(bx, by, TREE_CONTROL_WIDTH, row_height));
            }
        } else {
            // No tree column — remove all disclosure nodes.
            for (_, child_node) in self.disclosure_nodes.drain() {
                cx.tree.remove_node(child_node);
            }
            self.tree_col_clip = None;
            self.node_check_inset = 0.0;
        }

        super::node_checks::reconcile_children(&self.core, &mut self.node_check_nodes, cx, &self.visible_rows, self.first_sorted, admitted_bool_window);

        // HAL391: CMS publishes the actual editor allocation. This body owns
        // viewport-relative Y (PM-017 R1b), just as for its disclosure children.
        // A tree-column-only child clip must not erase a real editor in another
        // column. Extend the existing child boundary from those same allocations;
        // disclosure admission above still requires its entire rect to fit.
        let session = self
            .core
            .borrow()
            .cms
            .edit_session()
            .and_then(|session| session.editor_node_id.map(|node| (node, session.row_id)));

        if let Some((editor, row)) = session {
            if cx
                .tree
                .node(editor)
                .is_some_and(|node| node.cell_editor_presentation == crate::core::appearance::CellEditorPresentation::CellIntegrated)
            {
                if let (Some(vi), Some(mut allocation)) = (self.visible_rows.iter().position(|visible| visible.node_id == row), cx.tree.get_rect(editor)) {
                    allocation.y = ((self.first_sorted + vi) as f64 * row_height as f64 - scroll_y) as f32;
                    cx.set_child_rect(editor, allocation);

                    let left = self.tree_col_clip.map_or(allocation.x, |clip| clip.x.min(allocation.x));
                    let right = self.tree_col_clip.map_or(allocation.right(), |clip| clip.right().max(allocation.right()));
                    self.tree_col_clip = Some(RectF::new(left, 0.0, right - left, available_height));
                }
            }
        }

        // Resident Boolean cells use that same prepared allocation for child
        // clipping and their integrated edge, independently of the tree column.
        for child in cx.tree.children(self_node_id) {
            if cx
                .tree
                .node(child)
                .is_some_and(|node| node.cell_editor_presentation == crate::core::appearance::CellEditorPresentation::CellIntegrated)
            {
                if let Some(allocation) = cx.tree.get_rect(child).filter(|rect| rect.width > 0.0 && rect.height > 0.0) {
                    let left = self.tree_col_clip.map_or(allocation.x, |clip| clip.x.min(allocation.x));
                    let right = self.tree_col_clip.map_or(allocation.right(), |clip| clip.right().max(allocation.right()));
                    self.tree_col_clip = Some(RectF::new(left, 0.0, right - left, available_height));
                }
            }
        }

        // Layout contract: size = viewport-constrained, content_size = total extent.
        // ScrollArea uses content_size for scroll domain (scrollbar sizing, max_scroll).
        let size = Size::new(available_width, available_height);
        let content_size = Size::new(content_width, content_height);

        // Retain reuse only for this qualified, childless fixed window; all other
        // cases keep the ordinary Layout path.
        if cx.content_owns_vertical_translation()
            && available_width.is_finite()
            && available_width > 0.0
            && available_height.is_finite()
            && available_height > 0.0
            && !self.visible_rows.is_empty()
            && self.disclosure_nodes.is_empty()
            && cx.tree.children(self_node_id).is_empty()
        {
            let core = self.core.borrow();
            if core.cell_source.is_none() && core.cms.edit_session().is_none() && core.layout_configuration != u64::MAX {
                self.fixed_window = core.cms.hts_mut().fixed_window_stamp().map(|stamp| (core.layout_configuration, stamp));
            }
        }

        LayoutResult::new(size, content_size)
    }

    /// Paints the cached visible rows, selection/focus/hover, guides, tree labels/icons
    /// and realized data cells using current resolved column slots.
    ///
    /// Per-row Y uses the existing f64 document product/subtraction before narrowing
    /// to viewport-relative coordinates. Horizontal translation stays with the scene.
    /// Consumes current prepared integrated editor edges and preserves the existing
    /// layer/clip/snap order; it neither queries CellSource for live values nor mounts
    /// an editor. Empty windows still emit their existing background with viewport height.
    ///
    /// Retains the implementation's debug metadata counter and clip-balance checks.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[crate::core::widget_tree::NodeId]) {
        let theme = cx.theme;
        let font_size = theme.typography.font_size;

        #[cfg(debug_assertions)]
        self.paint_query_count.set(0);

        // Debug-only clip stack depth guard.
        #[cfg(debug_assertions)]
        let mut clip_depth: i32 = 0;

        // Content width for row backgrounds — must span full scrollable width.
        let content_width = self.core.borrow().cms.hts().column_layout().total_width();
        let row_bg_width = content_width.max(rect.width);

        if self.visible_rows.is_empty() {
            // Empty viewport still gets a row-background substrate, viewport-bounded.
            cx.scene
                .push_rect(RectF::new(rect.x, rect.y, row_bg_width, rect.height), theme.navigation_row_background(), LAYER_CONTENT - 2, None);
            return;
        }

        let core = self.core.borrow();
        let row_height = core.cms.hts().row_height();
        let indent_step = core.indent_step;
        let tree_col_id = core.tree_column_id;
        let slots: Vec<_> = core.cms.hts().column_layout().body_slots().collect();
        let sep_slots: Vec<_> = core.cms.hts().column_layout().header_slots().collect();
        let hovered_sep = core.hovered_separator;
        let active_sep = core.active_resize_separator;
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |link| link.get());
        // SPEC-PM-017 R1b / INV-PM-017-3: the f64 scroll offset feeds the
        // single subtraction in row_y_abs; nothing downstream sees
        // content-magnitude Y.
        let scroll_y = core.cms.hts().scroll_offset();

        let first_sorted = self.first_sorted;

        let sf = cx.scene.scale_factor();
        let base_x = snap_to_physical(rect.x, sf);
        let snapped_y = snap_to_physical(rect.y, sf);

        // INV-TV-PAINT-CONTENT-COORDS (R1b form): canonical Y for every
        // per-row primitive — now viewport-relative. The content-space
        // product and the scroll subtraction happen in f64 (INV-PM-017-3);
        // only the small viewport-local result narrows to f32.
        let row_y_abs = |vi: usize| -> f32 {
            let content_y = (first_sorted + vi) as f64 * row_height as f64;
            snapped_y + (content_y - scroll_y) as f32
        };

        // INV-TV-BG-VISIBLE-EXTENT: background height follows the visible-row extent,
        // at least the viewport height. Selection fills follow on the same low row
        // band, while guides and content use their existing higher layers.
        let bg_height = (self.visible_rows.len() as f32 * row_height).max(rect.height);
        cx.scene
            .push_rect(RectF::new(base_x, row_y_abs(0), row_bg_width, bg_height), theme.navigation_row_background(), LAYER_CONTENT - 2, None);

        // Precompute column slot lookups — deterministic, no per-row iteration dependence.
        let tree_slot = tree_col_id.and_then(|id| slots.iter().find(|s| s.column_id == id).copied());

        // Resolve row hover, selection fill and focused-row outline through existing precedence.
        let list_colors = &theme.colors.list;
        for (i, vr) in self.visible_rows.iter().enumerate() {
            let is_selected = core.selection.is_selected(vr.node_id);
            let is_focused = core.selection.is_focused(vr.node_id);
            let is_hovered = Some(vr.node_id) == core.hovered_node;
            if is_selected || is_focused || is_hovered {
                let row_y = row_y_abs(i);
                let row_rect = RectF::new(base_x, row_y, row_bg_width, row_height);
                // Hover yields to selection; the focused-row outline keeps its higher layer.
                if is_hovered && !is_selected {
                    cx.scene.push_rect(row_rect, list_colors.row_hover, LAYER_CONTENT - 2, None);
                }
                if is_selected {
                    let sel_color = if core.focused { list_colors.row_selected } else { list_colors.row_selected_inactive };
                    cx.scene.push_rect(row_rect, sel_color, LAYER_CONTENT - 2, None);
                    if theme.desktop_row_selection() {
                        let mark = RectF::new(row_rect.x + scroll_x, row_rect.y, rect.width.min(3.0), row_rect.height);
                        cx.scene.push_rect(mark, list_colors.selection_indicator, LAYER_CONTENT - 1, None);
                    }
                }
                if is_focused {
                    cx.scene.push_border_rect(row_rect, theme.colors.borders.focus, 1.0, LAYER_CONTENT, None);
                }
            }
        }

        // --- Guide lines (clipped to tree column) ---
        if let Some(ts) = tree_slot {
            let tree_col_x = base_x + ts.x;

            let row_projections: Vec<_> = self
                .visible_rows
                .iter()
                .enumerate()
                .map(|(vi, vr)| RowProjection {
                    row_id:    RowId::from_raw(vr.row_index as u64),
                    row_index: vi,
                    // SPEC-PM-017 R1b: viewport-relative, single f64 subtraction.
                    y_offset:  ((first_sorted + vi) as f64 * row_height as f64 - scroll_y) as f32,
                    height:    row_height,
                })
                .collect();

            // INV-TV-GUIDES-VISIBLE-RANGE: projections and clip Y are already
            // viewport-relative; the ordinary content-owned path adds no scene Y shift.
            // INV-CLIP-EDGE-ON-SEPARATOR: right edge uses the canonical slot separator X.
            let content_top = row_y_abs(0);
            let content_h = self.visible_rows.len() as f32 * row_height;
            let tree_col_sep_x = snap_to_physical(base_x + ts.x + ts.width - 1.0, sf);
            let tree_clip_w = (tree_col_sep_x - tree_col_x).max(0.0);
            let clip = RectF::new(tree_col_x, content_top, tree_clip_w, content_h);
            cx.scene.begin_clip(clip, None);
            #[cfg(debug_assertions)]
            {
                clip_depth += 1;
            }

            let guide_color = theme
                .data_view_guide_ink()
                .unwrap_or_else(|| tree_paint::compute_guide_color(theme.navigation_row_background(), theme.colors.list.text));
            let guide_rects: Vec<RectF> = tree_paint::build_tree_guide_rects(
                &row_projections,
                &self.visible_rows,
                tree_col_x + self.node_check_inset,
                indent_step,
                GUIDE_LINE_WIDTH,
                rect.y,
                sf,
                // SPEC-PM-017 R1b: keep the dot pattern content-anchored.
                (scroll_y.floor() as i64).rem_euclid(2) as i32,
            );
            // Guide mesh at LAYER_CONTENT - 1: above background, below disclosure
            // toggles and icons (LAYER_CONTENT). Toggles must render above guides.
            cx.scene.push_rect_mesh(&guide_rects, guide_color, LAYER_CONTENT - 1);

            cx.scene.end_clip();
            #[cfg(debug_assertions)]
            {
                clip_depth -= 1;
            }
        }

        let mut integrated_edges = Vec::new();
        // Cached cell content and prepared editor edges; disclosures remain real children.
        for (i, vr) in self.visible_rows.iter().enumerate() {
            let row_y = row_y_abs(i);
            let indent = vr.depth as f32 * indent_step;
            let is_selected = core.selection.is_selected(vr.node_id);
            let text_color = if is_selected { list_colors.text_selected } else { list_colors.text };

            #[cfg(debug_assertions)]
            self.paint_query_count.set(self.paint_query_count.get() + 4);

            for slot in &slots {
                let cell_x = base_x + slot.x;
                // INV-CLIP-EDGE-ON-SEPARATOR: Clip right edge matches separator X.
                let col_sep_x = snap_to_physical(base_x + slot.x + slot.width - 1.0, sf);
                let cell_clip_w = (col_sep_x - cell_x).max(0.0);
                let cell_rect = RectF::new(cell_x, row_y, cell_clip_w, row_height);

                if cx.has_cell_editor_edge(vr.node_id, slot.column_id) {
                    integrated_edges.push((vr.node_id, slot.column_id, RectF::new(cell_x, row_y, slot.width, row_height), is_selected, false));
                    continue;
                }

                if tree_slot.map_or(false, |s| s.column_id == slot.column_id) {
                    cx.scene.begin_clip(cell_rect, None);
                    #[cfg(debug_assertions)]
                    {
                        clip_depth += 1;
                    }
                    // Tree-column icon and label stay inside this cell's existing clip.
                    let icon_size = tree_icon_size(row_height);
                    let icon_x = cell_x + self.node_check_inset + indent + indent_step;
                    let icon_y = row_y + (row_height - icon_size) / 2.0;

                    let icon_color = if vr.has_children { cx.theme.colors.icons.folder } else { cx.theme.colors.icons.file };

                    if vr.has_children {
                        let folder_id = if vr.expanded { IconId::FOLDER_OPEN } else { IconId::FOLDER };
                        if let Some(def) = cx.icon_registry.get_for_size(folder_id, icon_size) {
                            cx.scene.push_icon(def, icon_x, icon_y, icon_size, icon_color, LAYER_CONTENT);
                        }
                    } else {
                        if let Some(def) = cx.icon_registry.get_for_size(IconId::FILE, icon_size) {
                            cx.scene.push_icon(def, icon_x, icon_y, icon_size, icon_color, LAYER_CONTENT);
                        }
                    }

                    let label_inset = self.node_check_inset + tree_label_inset(row_height, indent_step);
                    let text_x = cell_x + indent + label_inset;
                    let max_w = cell_clip_w - indent - label_inset;

                    if max_w > 0.0 && !vr.label.is_empty() {
                        let run = theme.ui_body(font_size).shape(cx.text_engine, &vr.label);
                        let text_y = row_y
                            + crate::core::text_engine::compute_control_text_baseline_y(row_height, run.ascent, run.descent, theme.typography.baseline_offset)
                            - run.ascent;
                        cx.text_engine.draw(&run, text_x, text_y, text_color, LAYER_CONTENT, cx.scene);
                    }

                    cx.scene.end_clip();
                    #[cfg(debug_assertions)]
                    {
                        clip_depth -= 1;
                    }
                } else if let Some(cell) = core.cms.realized_cell_value(vr.node_id, slot.column_id) {
                    // Non-tree values use the existing self-clipping CMS cached-cell painter.
                    core.cms.paint_one_cell(cx, cell, cell_rect, is_selected);
                }
            }
        }

        // Consume prepared edges after ordinary cached cell content.
        cx.paint_cell_editor_edges(integrated_edges.iter().copied());

        // INV-RESIZE-VISUAL-CONSISTENCY / INV-SEP-Z-PRIORITY: header_slots
        // supplies the existing separator boundaries. Snapped X remains content-space
        // for ordinary horizontal scene translation; Y stays at the viewport top.
        // SPEC-PM-007: normal layer +1, active/hover layer +2.
        {
            let inter_column_slots = &sep_slots[..sep_slots.len().saturating_sub(1)];

            // Normal one-unit separator strokes.
            for slot in inter_column_slots {
                let is_active = active_sep == Some(slot.column_id);
                let is_hovered = hovered_sep == Some(slot.column_id);
                if is_active || is_hovered {
                    continue;
                }

                let sep_x = snap_to_physical(base_x + slot.x + slot.width - 1.0, sf);
                // PM017 R1b: viewport-top Y needs no compensating counter-scroll.
                let sep_rect = RectF::new(sep_x, rect.y, 1.0, rect.height);
                cx.paint_cell_grid_separator(sep_rect, cx.theme.colors.borders.subtle, LAYER_CONTENT + 1, &integrated_edges);
            }

            // Active/hovered two-unit strokes retain priority over the normal pass.
            for slot in inter_column_slots {
                let is_active = active_sep == Some(slot.column_id);
                let is_hovered = hovered_sep == Some(slot.column_id);
                if !is_active && !is_hovered {
                    continue;
                }

                let sep_x = snap_to_physical(base_x + slot.x + slot.width - 1.0, sf);
                let (sep_w, sep_color) = if is_active {
                    (2.0, cx.theme.colors.borders.focus)
                } else {
                    (2.0, cx.theme.colors.borders.default)
                };
                let sep_rect = RectF::new(sep_x, rect.y, sep_w, rect.height);
                cx.paint_cell_grid_separator(sep_rect, sep_color, LAYER_CONTENT + 2, &integrated_edges);
            }
        }

        drop(core);

        // Clip stack balance assertion.
        #[cfg(debug_assertions)]
        debug_assert_eq!(clip_depth, 0, "Clip stack imbalance in TreeViewBody::paint()");

        // INV-TV-3: Assert paint metadata queries bounded by O(n_visible).
        #[cfg(debug_assertions)]
        {
            let n = self.visible_rows.len();
            let count = self.paint_query_count.get();
            debug_assert!(count <= n * 4, "INV-TV-3 violation: paint metadata queries ({}) exceed 4 * visible_rows ({})", count, n * 4);
        }
    }

    /// Handles the body's delivered pointer route with Target admission and existing
    /// Capture continuations for range dragging or activation.
    ///
    /// Records the body widget ID only if absent. Primary Down excludes separators,
    /// commits Shift range selection/capture or the existing Select/Toggle action,
    /// and may arm a plain leaf activation. Hover dirties Paint only on identity
    /// change; range Move replaces the anchored range on a different row. Ordinary
    /// range Up ends an active drag without an additional button filter in that branch.
    ///
    /// HAL371 completion requires the original pointer/body/leaf/topology and current
    /// capture, plus matching qualified primary Up. Invalid terminals clear the press;
    /// release is requested only where owned, before callback delivery after qualification
    /// borrows end. The consumer must enqueue the ID for deferred domain revalidation.
    /// Canonical multiclick metadata is an original press, not another activation.
    ///
    /// Target primary DoubleClick bubbles separators, queues parent Toggle or attempts
    /// editable non-tree cell entry through CMS. TripleClick retains only its actual
    /// multiclick arm. Other branch consumption and framework input authority are unchanged.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Publish this body identity only while the shared slot is absent.
        if self.core.borrow().body_widget_id.is_none() {
            self.core.borrow_mut().body_widget_id = Some(cx.widget_id);
        }

        // Ordinary row input is Target-owned. Only the current drag/activation
        // facts below admit Capture continuations; disclosure children keep their own Target.
        let drag_active = self.core.borrow().selection_drag_active;
        let activation_active = self.core.borrow().activation_press.is_some();
        let activation_capture_event = activation_active
            && matches!(event, Event::Pointer(pe) if matches!(pe.kind,
                PointerEventKind::Move | PointerEventKind::DragStart | PointerEventKind::Up));

        if phase != EventPhase::Target && !((drag_active || activation_capture_event) && phase == EventPhase::Capture) {
            return false;
        }

        if let Event::Pointer(pe) = event {
            if activation_active && self.handle_activation_press(cx, pe) {
                return true;
            }
        }

        // The canonical router represents a second/third physical Down by
        // DoubleClick/TripleClick instead of also emitting an ordinary Down.
        // Arm that original cycle once; only its matching Up can activate.
        let multiclick_armed = if let Event::Pointer(pe) = event {
            matches!(pe.kind, PointerEventKind::DoubleClick | PointerEventKind::TripleClick) && self.arm_activation_press(cx, pe)
        } else {
            false
        };

        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }

                    let Some(rect) = cx.widget_global_rect() else {
                        return false;
                    };

                    // If click is on a column separator, don't consume — allow bubble
                    // to TreeView for resize arming (INV-RESIZE-ARM-FORWARDING).
                    let local_x = pe.global_pos.0 - rect.x;
                    if self.is_on_separator(local_x) {
                        return false;
                    }

                    let local_y = pe.global_pos.1 - rect.y;
                    if let Some(vi) = self.hit_test_row(local_y) {
                        let node_id = self.visible_rows[vi].node_id;

                        if pe.modifiers.shift {
                            // Shift Down commits ExtendTo now; later range moves
                            // replace the same anchored range. Capture stays with this body.
                            let mut core = self.core.borrow_mut();
                            core.selection_drag_anchor = Some(node_id);
                            core.selection_drag_active = true;
                            core.selection_drag_last = Some(node_id);
                            let core_ref = &mut *core;
                            reduce_ordered_selection(&mut core_ref.selection, OrderedSelectionAction::ExtendTo { key: node_id }, &*core_ref.cms.hts());
                            drop(core);

                            cx.capture_pointer(PointerButton::Primary);
                            cx.invalidate_layout();
                        } else {
                            // Non-shift click: terminate any prior drag session.
                            let action = if pe.modifiers.ctrl || pe.modifiers.meta {
                                OrderedSelectionAction::Toggle { key: node_id }
                            } else {
                                OrderedSelectionAction::Select { key: node_id }
                            };

                            let mut core = self.core.borrow_mut();
                            core.selection_drag_anchor = None;
                            core.selection_drag_active = false;
                            core.selection_drag_last = None;
                            let core_ref = &mut *core;
                            reduce_ordered_selection(&mut core_ref.selection, action, &*core_ref.cms.hts());
                            drop(core);

                            self.arm_activation_press(cx, pe);
                            cx.invalidate_layout();
                        }

                        return true;
                    }

                    false
                }
                PointerEventKind::Move => {
                    // Resolve the row under the pointer once (visible-row index → node id).
                    let Some(rect) = cx.widget_global_rect() else {
                        return false;
                    };

                    let local_y = pe.global_pos.1 - rect.y;
                    let hit_vi = self.hit_test_row(local_y);
                    let hit_node = hit_vi.map(|vi| self.visible_rows[vi].node_id);

                    // PM-018: an input frame does not invalidate retained paint.
                    // Only a changed row identity dirties this body's fragment.
                    {
                        let mut core = self.core.borrow_mut();

                        if core.hovered_node != hit_node {
                            core.hovered_node = hit_node;
                            drop(core);

                            cx.invalidate_paint();
                        }
                    }

                    // Drag-select continuation (only while a drag session is active).
                    let core_ref = self.core.borrow();
                    if !core_ref.selection_drag_active {
                        return false;
                    }

                    if core_ref.selection_drag_anchor.is_none() {
                        return false;
                    }

                    drop(core_ref);

                    if let Some(current_id) = hit_node {
                        // Extend only after the pointer reaches another row; the
                        // reducer replaces the existing anchored range.
                        if self.core.borrow().selection_drag_last != hit_node {
                            let mut core = self.core.borrow_mut();
                            core.selection_drag_last = hit_node;
                            let core_ref = &mut *core;
                            reduce_ordered_selection(&mut core_ref.selection, OrderedSelectionAction::ExtendTo { key: current_id }, &*core_ref.cms.hts());
                            drop(core);

                            cx.invalidate_layout();
                        }
                    }

                    true
                }
                PointerEventKind::Up => {
                    let mut core = self.core.borrow_mut();

                    if !core.selection_drag_active {
                        return false;
                    }

                    // Range gesture: selection was committed on press and during
                    // any drag-move. Just clear drag state.
                    core.selection_drag_anchor = None;
                    core.selection_drag_active = false;
                    core.selection_drag_last = None;
                    drop(core);

                    cx.release_pointer();
                    cx.invalidate_layout();
                    true
                }
                PointerEventKind::DoubleClick => {
                    if phase != EventPhase::Target {
                        return false;
                    }

                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }

                    let Some(rect) = cx.widget_global_rect() else {
                        return false;
                    };

                    // INV-SEPARATOR-DBLCLICK-NOT-CONSUMED: If on separator, bubble.
                    let local_x = pe.global_pos.0 - rect.x;
                    if self.is_on_separator(local_x) {
                        return false;
                    }

                    let local_y = pe.global_pos.1 - rect.y;
                    if let Some(vi) = self.hit_test_row(local_y) {
                        let vr = &self.visible_rows[vi];
                        if vr.has_children {
                            let node_id = vr.node_id;
                            // Queue stable-ID parent Toggle; facade Update owns
                            // application and later focus/reveal choreography (INV-337-M1).
                            self.core.borrow_mut().topology_intents.push(TreeTopologyIntent::Toggle { node_id });
                            cx.invalidate_layout();
                            return true;
                        }
                    }

                    // A non-parent double-click can attempt an actual editable, non-tree cell.
                    let scroll_x = self.core.borrow().horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());
                    let hit = self
                        .core
                        .borrow()
                        .cms
                        .hit_test_cell(local_x, local_y, self.viewport_height, self.first_sorted, &self.visible_rows, scroll_x);
                    if let Some((row_id, column_id)) = hit {
                        let core = self.core.borrow();
                        let cell = if core.tree_column_id == Some(column_id) {
                            None
                        } else {
                            core.cell_source.as_ref().and_then(|src| src.borrow().cell(row_id, column_id))
                        };
                        drop(core);

                        if let Some(cell) = cell {
                            let entered = self.core.borrow_mut().cms.try_enter_edit(row_id, column_id, &cell.value, cell.editable);

                            if entered {
                                cx.invalidate_layout();
                                return true;
                            }
                        }
                    }
                    multiclick_armed
                }
                PointerEventKind::TripleClick => multiclick_armed,
                _ => false,
            },
            _ => false,
        }
    }

    /// Receives the existing ScrollArea `f32` offset and widens it at the HTS boundary.
    ///
    /// A difference below `0.01` returns `false`. Otherwise attempts fixed-window reuse
    /// only for finite input, no source/edit session or queued topology, matching
    /// layout configuration and a current realized-range/stamp check. Refusal discards
    /// the candidate and calls the existing HTS scroll operation.
    ///
    /// Returns `true` for the dispatcher to apply the selected scroll invalidation;
    /// this method does not invent a separate scroll authority.
    fn sync_scroll(&mut self, scroll_y: f32) -> bool {
        let core = self.core.borrow();
        let mut hts = core.cms.hts_mut();
        let prev = hts.scroll_offset();

        // SPEC-PM-017: the f32 inbound offset is a rung-3 limitation
        // (ScrollArea core is still f32); widen at the boundary.
        if (scroll_y as f64 - prev).abs() < 0.01 {
            return false;
        }

        // SPEC-HAL-337 INV-337-S1 (draft) brings the pane's vertical offset in through ScrollArea sync.
        let reused = scroll_y.is_finite()
            && core.cell_source.is_none()
            && core.cms.edit_session().is_none()
            && core.topology_intents.is_empty()
            && self.fixed_window.as_mut().is_some_and(|(configuration, stamp)| {
                if *configuration != core.layout_configuration {
                    return false;
                }

                let realized = self.first_sorted..self.first_sorted + self.visible_rows.len();
                hts.scroll_within_fixed_window(scroll_y as f64, realized, stamp)
            });

        if !reused {
            self.fixed_window = None;
            hts.scroll_to(scroll_y as f64);
        }

        true
    }

    /// Selects Paint while a fixed-window candidate remains stored, otherwise Layout.
    ///
    /// The scroll-sync operation performs reuse qualification; this query does not
    /// independently revalidate the candidate or issue dirty work.
    fn scroll_sync_invalidation(&self) -> ScrollSyncInvalidation {
        if self.fixed_window.is_some() {
            ScrollSyncInvalidation::Paint
        } else {
            ScrollSyncInvalidation::Layout
        }
    }

    /// Consumes the core's one-shot requested vertical offset, returning `None` when
    /// none remains.
    ///
    /// The existing scroll owner applies the request; reading it schedules no work.
    fn take_requested_scroll_y(&mut self) -> Option<f32> {
        self.core.borrow_mut().requested_scroll_y.take()
    }

    /// Clears an existing row-hover identity and requests Paint invalidation only
    /// when one was present.
    ///
    /// Selection and row focus are left unchanged.
    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        let mut core = self.core.borrow_mut();

        if core.hovered_node.is_some() {
            core.hovered_node = None;
            drop(core);

            cx.invalidate_paint();
        }
    }

    /// Clears the activation press only when its recorded pointer matches `pointer`.
    ///
    /// This implementation leaves range-selection state unchanged and does not use
    /// the cancellation reason. Actual capture retirement remains framework-owned.
    fn on_pointer_capture_cancel(&mut self, _cx: &mut EventContext, pointer: PointerId, _reason: crate::core::event::CancellationReason) {
        let mut core = self.core.borrow_mut();

        if core.activation_press.is_some_and(|press| press.pointer == pointer) {
            core.activation_press = None;
        }
    }

    /// Clears the fixed-window candidate and pending leaf-activation press on unmount.
    ///
    /// Actual child teardown and Capture cleanup remain with the framework owners.
    fn on_unmount(&mut self) {
        self.fixed_window = None;
        self.core.borrow_mut().activation_press = None;
    }

    /// Copies interior separator X positions `slot.x + slot.width - 1.0` in content
    /// coordinates for the existing ScrollArea geometry projection.
    ///
    /// Returns `None` without resolved column layout, or `Some` with an empty vector
    /// for at most one slot. These positions grant no resize routing or capture.
    fn separator_hit_bands(&self) -> Option<Vec<f32>> {
        let core = self.core.borrow();
        let hts = core.cms.hts();
        let layout = hts.try_column_layout()?;
        let slots: Vec<_> = layout.header_slots().collect();

        if slots.len() <= 1 {
            return Some(Vec::new());
        }

        let bands = slots[..slots.len() - 1].iter().map(|slot| slot.x + slot.width - 1.0).collect();
        Some(bands)
    }

    /// Returns the stable widget identity created with this body.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Requests viewport constraints from the ordinary parent layout owner.
    ///
    /// This boolean does not manufacture an allocation or child clip.
    fn needs_viewport_constraint(&self) -> bool {
        true
    }

    /// Returns the concrete `TreeViewBody` name for widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "TreeViewBody"
    }

    /// Copies the last Layout's child clip: the tree-column boundary, extended from
    /// an actual qualified CellIntegrated editor allocation when present.
    ///
    /// Returns `None` if no boundary was prepared. Ordinary traversal owns coordinate
    /// conversion and applying that clip.
    fn clip_bounds(&self) -> Option<RectF> {
        self.tree_col_clip
    }
}

// Concrete downcast access required by the existing Widget interface.
impl crate::core::widget::WidgetDowncast for TreeViewBody {
    /// Borrows this concrete body through the shared widget downcast interface.
    fn as_any(&self) -> &dyn Any {
        self
    }

    /// Borrows this concrete body mutably through the widget downcast interface.
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
