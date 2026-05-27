// =============================================================================
// SPEC-HAL-260A §4.1, §6.1: PropertyEditorBody — body region content widget
// =============================================================================
//
// PropertyEditorBody is the row-content widget inside the ScrollArea inside
// the PE Outer composite (§4.1). It owns layout, paint, and body pointer
// events. PE Outer owns keyboard handling, column resize, focus scope, and
// capture coordination — Body does NOT.
//
// Body shares state with PE Outer through `Rc<RefCell<PropertyEditorCore>>`
// (§8.3). All HTS topology, selection, edit session, and policy live in
// `core`; Body holds only layout-cached fields and child-pool storage.
//
// Child mounting strategy (SPEC §6.1):
//
//   | Mechanism                  | Storage                                  |
//   |----------------------------|------------------------------------------|
//   | Disclosure-toggle pool     | HashMap<u64, NodeId>                     |
//   | Always-mounted Bool editor | HashMap<(u64, ColumnId), NodeId>         |
//   | Active edit session        | core.edit_session: Option<EditSession>   |
//
// `current_edit_node` tracks the NodeId of the currently-mounted edit
// editor child, used by B6's edit-session reconciliation to remove the
// editor when `core.edit_session` clears (deferred tree-structural
// mutation — INV-PE-TREE-DEFERRED).
//
// Structural parallel: TreeViewBody (`src/widgets/tree_view/body.rs:134`).
// PE Body diverges by carrying two pools (TreeView has one — disclosure)
// and an edit-session tracking field.
//
// B1 establishes only the struct and Widget trait skeleton. Real bodies
// for layout, paint, child reconciliation, and pointer events land in
// B2–B7.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::core::event::{Event, EventPhase, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size, snap_to_physical};
use crate::core::ordered_selection::{OrderedIndex, OrderedSelectionAction};
use crate::core::scene::{LAYER_CONTENT, LAYER_FOCUS};
use crate::core::text_engine::compute_control_text_baseline_y;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, WidgetKey};
use crate::engines::cell_source::PropertyValue;
use crate::engines::hierarchical::VisibleRow;
use crate::utils::id::WidgetInternalId;
use crate::widgets::checkbox::Checkbox;
use crate::widgets::disclosure_toggle::DisclosureToggle;
use crate::widgets::tabular_view::column::ColumnId;

use super::core::{ColumnIntent, EditIntent, PEIntent, PropertyEditorCore, TreeIntent};
use super::editor_registry::create_edit_widget;
use crate::engines::cell_source::Cell;
use crate::engines::cell_source::{PermissionAction, PermissionQuery, PermissionResult};

use super::types::{ColumnKind, EditExitReason, PropertyNodeKind};

/// SPEC-HAL-260A §14.3: tree indentation per depth level (pixels).
/// Matches the established PE visual cadence carried over from SPEC-HAL-260.
const TREE_INDENT_STEP: f32 = 20.0;

/// SPEC-HAL-260A §14.3 / §6.1: width reserved for the disclosure-toggle
/// child widget in the tree column. Body reserves this horizontal slot in
/// every row's tree cell; the `DisclosureToggle` child (mounted by B4) is
/// positioned within it. Body does not render the disclosure indicator
/// itself.
const TREE_CONTROL_WIDTH: f32 = 16.0;

/// Hit-test slop for column separator detection (pixels, each side).
/// PointerDown within this distance of a separator's centerline bubbles
/// to outer/header for resize-arming (INV-RESIZE-ARM-FORWARDING).
/// Matches `TreeViewBody`'s value.
const SEPARATOR_HIT_HALF_WIDTH: f32 = 3.0;

/// SPEC-HAL-260A §4.1, §6.1: row-content widget inside PE Outer's
/// ScrollArea. Shares `PropertyEditorCore` with PE Outer through
/// `Rc<RefCell<...>>`. Owns layout, paint, body pointer events; does NOT
/// own keyboard handling, focus scope, or capture coordination.
pub struct PropertyEditorBody {
    id: WidgetInternalId,
    core: Rc<RefCell<PropertyEditorCore>>,

    // ------------------------------------------------------------------------
    // Cached from layout (§14.2). Read by paint, hit-test, and child
    // reconciliation. Populated in B2.
    // ------------------------------------------------------------------------
    /// Visible rows snapshot from the last layout pass.
    visible_rows: Vec<VisibleRow>,
    /// Index of the first visible row in the sorted enumeration, computed
    /// during layout from `scroll_offset / row_height`. Read by paint and
    /// hit-test (B3 / B7) — never recomputed from scroll offset.
    first_sorted: usize,
    /// Viewport height from the last layout pass.
    viewport_height: f32,
    /// Content height (total scrollable extent) from the last layout pass.
    content_height: f32,
    /// Tree-column clip rect in widget-local coordinates. Used by
    /// `clip_bounds()` to constrain disclosure-toggle children to the tree
    /// column boundary. Populated in B2.
    tree_col_clip: Option<RectF>,

    // ------------------------------------------------------------------------
    // Child pools (SPEC §6.1). Reconciled every layout pass in B4 / B5.
    // ------------------------------------------------------------------------
    /// Disclosure-toggle child widget NodeIds keyed by stable node_id.
    /// Mounted when the row has children AND is visible; unmounted otherwise.
    /// Identical pattern to TreeViewBody. Reconciled in B4.
    disclosure_toggles: HashMap<u64, NodeId>,
    /// Always-mounted Bool editor (Checkbox) NodeIds keyed by `(node_id,
    /// column_id)`. Mounted when the cell is `Bool` AND visible AND
    /// `permission_check(Edit)` permits; unmounted otherwise. Reconciled
    /// in B5.
    always_mounted_editors: HashMap<(u64, ColumnId), NodeId>,

    // ------------------------------------------------------------------------
    // Active edit-session tracking (SPEC §6.3, §6.5, §14.2 step 6).
    // ------------------------------------------------------------------------
    /// NodeId of the currently-mounted edit-session editor child, if any.
    /// Used by B6 to remove the editor from the tree when
    /// `core.edit_session` clears (INV-PE-TREE-DEFERRED — tree-structural
    /// mutations happen in layout, not in event handlers).
    current_edit_node: Option<NodeId>,
    /// `(row_id, column_id)` of the cell whose editor is mounted as
    /// `current_edit_node`. Tracks tree truth, not state truth — set in
    /// the same layout step that calls `add_child` for the editor, cleared
    /// in the same step that calls `remove_node`. Paired with
    /// `current_edit_node`: both are `Some` together or `None` together,
    /// never one without the other.
    ///
    /// Read by paint to decide `is_edit_cell` during the gap between a
    /// commit/cancel event (which clears `core.edit_session` synchronously)
    /// and the layout pass that removes the editor child from the tree
    /// (INV-PE-TREE-DEFERRED). During that gap, `edit_session_cell` is
    /// `None` but the editor child is still mounted; Body MUST skip inline
    /// cell-value drawing for the cell or both renderings paint at the
    /// same rect.
    current_edit_cell: Option<(u64, ColumnId)>,
}

impl PropertyEditorBody {
    /// Construct a new PropertyEditorBody sharing the given core with PE
    /// Outer. Called from PE Outer's constructor in Phase O.
    pub(crate) fn new(core: Rc<RefCell<PropertyEditorCore>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            core,
            visible_rows: Vec::new(),
            first_sorted: 0,
            viewport_height: 0.0,
            content_height: 0.0,
            tree_col_clip: None,
            disclosure_toggles: HashMap::new(),
            always_mounted_editors: HashMap::new(),
            current_edit_node: None,
            current_edit_cell: None,
        }
    }

    /// Hit-test: viewport-local Y → visible row index.
    ///
    /// `local_y` is viewport-local (pointer global Y − widget global rect Y).
    /// Adds scroll offset to convert to content Y, maps to sorted row index,
    /// then offsets by `first_sorted` to get an index into
    /// `self.visible_rows`. Mirror of `TreeViewBody::hit_test_row`.
    fn hit_test_row(&self, local_y: f32) -> Option<usize> {
        let core = self.core.borrow();
        let row_height = core.cms.hts().row_height();
        let scroll_offset = core.cms.hts().scroll_offset();
        drop(core);

        if row_height <= 0.0 || local_y < 0.0 || local_y >= self.viewport_height {
            return None;
        }

        let content_y = local_y + scroll_offset;
        let sorted_index = (content_y / row_height).floor() as usize;

        if sorted_index < self.first_sorted {
            return None;
        }
        let vi = sorted_index - self.first_sorted;
        if vi < self.visible_rows.len() {
            Some(vi)
        } else {
            None
        }
    }

    /// Hit-test: viewport-local (X, Y) → (node_id, column_id).
    ///
    /// Combines `hit_test_row` for the row axis with a body-slot scan for
    /// the column axis. Horizontal scroll is folded in via
    /// `horizontal_scroll_link`. Returns None if either axis misses — row
    /// outside the visible range OR X outside every column slot. NonData
    /// (tree) columns are returned same as Data columns; the caller
    /// classifies via `column_kinds` if needed.
    fn hit_test_cell(&self, local_x: f32, local_y: f32) -> Option<(u64, ColumnId)> {
        let vi = self.hit_test_row(local_y)?;
        let node_id = self.visible_rows.get(vi)?.node_id;

        let core = self.core.borrow();
        // SPEC-HAL-260A §5.5.1 / §10.5: band rows (Section / SubSection)
        // are hit-tested as whole-row units, not as collections of
        // cells. `hit_test_cell` returns `None` for any pointer over a
        // band row — disclosure click routing, hover signal, focus, and
        // activation flow through `hit_test_row` + `is_section_row` at
        // the call sites (PointerMove, PointerDown, DoubleClick). The
        // disclosure-toggle child widget handles its own pointer events
        // via the widget-tree hit-test, unaffected by this branch.
        if core.is_section_row(node_id) {
            return None;
        }
        let scroll_x = core
            .horizontal_scroll_link
            .as_ref()
            .map_or(0.0, |l| l.get());
        // SPEC-HAL-168 INVARIANT-6: event-path code must read column
        // geometry via the non-panicking gate. `set_column_width` (called
        // from PE's column-resize Move handler) invalidates geometry and
        // schedules a re-layout; Move events arriving before that layout
        // pass see `resolved == false`. Returning None matches the
        // "no-hit" outcome already produced when the X lands in any
        // non-column gap — the next event after re-resolve computes
        // against fresh geometry.
        let slots: Vec<_> = core.cms.hts().try_column_layout()?.body_slots().collect();
        drop(core);

        let geometry_x = local_x + scroll_x;
        let col_id = slots
            .iter()
            .find(|s| geometry_x >= s.x && geometry_x < s.x + s.width)
            .map(|s| s.column_id)?;
        Some((node_id, col_id))
    }

    /// Check whether viewport-local X falls on a column separator.
    ///
    /// PointerDown on a separator bubbles to outer/header for
    /// resize-arming instead of being consumed as a row click
    /// (INV-RESIZE-ARM-FORWARDING). Slop is symmetric around each
    /// separator's centerline (`slot.x + slot.width - 1.0`). Mirror of
    /// `TreeViewBody::is_on_separator`.
    fn is_on_separator(&self, local_x: f32) -> bool {
        let core = self.core.borrow();
        let scroll_x = core
            .horizontal_scroll_link
            .as_ref()
            .map_or(0.0, |l| l.get());
        // SPEC-HAL-168 INVARIANT-6: event-path read gate. Geometry can be
        // invalidated mid-drag by `set_column_width` and not yet re-
        // resolved. Returning false matches the "no separator under
        // pointer" outcome — the click bubbles to outer/header for
        // resize-arming as it would for any non-separator X.
        let slots: Vec<_> = match core.cms.hts().try_column_layout() {
            Some(view) => view.body_slots().collect(),
            None => return false,
        };
        drop(core);

        if slots.len() <= 1 {
            return false;
        }

        let geometry_x = local_x + scroll_x;
        slots[..slots.len() - 1].iter().any(|slot| {
            (geometry_x - (slot.x + slot.width - 1.0)).abs() <= SEPARATOR_HIT_HALF_WIDTH
        })
    }
}

impl Widget for PropertyEditorBody {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let available_width = constraints.max_width;
        let available_height = constraints.max_height;

        // SPEC §14.2 steps 1–3 + step 7 (partial): pull all HTS-derived
        // values inside one mut borrow, derive cached state outside.
        //
        // PE Outer (Phase O) is responsible for calling
        // `hts.resolve_geometry(width, scale_factor)` BEFORE this layout
        // runs (mirrors TreeView's composite-level resolve at
        // `tree_view.rs:805`). `column_layout()` and `total_width()` would
        // panic in debug otherwise (assert_resolved_for_epoch).
        let mut core = self.core.borrow_mut();
        core.cms.hts_mut().set_viewport_height(available_height);
        let (visible, total_count) = core.cms.hts_mut().visible_rows_with_total();
        let row_height = core.cms.hts().row_height();
        let scroll_offset = core.cms.hts().scroll_offset();
        let content_width = core.cms.hts().column_layout().total_width();
        let tree_col_id = core.tree_column_id;
        let tree_slot_geom = core
            .cms
            .hts()
            .column_layout()
            .body_slots()
            .find(|s| Some(s.column_id) == tree_col_id)
            .map(|s| (s.x, s.width));
        drop(core);

        // SPEC §14.2 step 3: derive cached state.
        self.visible_rows = visible;
        self.viewport_height = available_height;
        let content_height = total_count as f32 * row_height;
        self.content_height = content_height;
        self.first_sorted = if row_height > 0.0 {
            (scroll_offset / row_height).floor() as usize
        } else {
            0
        };

        // SPEC-PM-016-R1: realize per-cell content for the current visible
        // window. Layout owns realization; paint reads only the CMS cache.
        // Pre-PM-016 PE paint called `cell()` per visible cell per paint
        // pass (body.rs pre-this-task line ~1096); the cache eliminates
        // that source traffic on the paint path.
        self.core
            .borrow_mut()
            .cms
            .realize_cell_values(&self.visible_rows);

        // SPEC §14.2 step 4: disclosure-toggle child reconciliation.
        // Mirrors TreeViewBody's pattern (tree_view/body.rs:268-369).
        // HTS is sole topology authority (SPEC-HAL-259); toggle widgets
        // request expansion via `core.cms.hts_mut().toggle_by_id(node_id)` and PE
        // re-reads the projection on the next layout pass.
        //
        // PE preset `TreeChromeConfig.disclosure_click_enabled` is false
        // (row double-click is the SPEC-preferred expand path, wired by
        // B7), but wiring `on_toggle` on the widget keeps a direct click
        // on the indicator zone working — matches TreeView pattern. The
        // preset is a hint, not a hard click block.
        let self_node_id = cx
            .current_node()
            .expect("PropertyEditorBody must have current_node during layout");

        if let Some((tree_slot_x, tree_slot_width)) = tree_slot_geom {
            // Eligibility: row has children AND the toggle's right edge
            // fits inside the tree-column clip boundary. Matches
            // TreeViewBody's effective_right derivation exactly so paint
            // (B3a) and reconciliation agree on which toggles render.
            let effective_right = tree_slot_x + tree_slot_width - 1.0;

            let eligible_ids: HashSet<u64> = self
                .visible_rows
                .iter()
                .filter(|vr| vr.has_children)
                .filter(|vr| {
                    let indent = vr.depth as f32 * TREE_INDENT_STEP;
                    let bx = tree_slot_x + indent + (TREE_INDENT_STEP - TREE_CONTROL_WIDTH) * 0.5;
                    bx + TREE_CONTROL_WIDTH <= effective_right
                })
                .map(|vr| vr.node_id)
                .collect();

            // Remove stale toggles (INV-CHILD-BOUNDED: pool stays bounded
            // by eligibility, not by historical mount state).
            let stale: Vec<u64> = self
                .disclosure_toggles
                .keys()
                .filter(|id| !eligible_ids.contains(id))
                .copied()
                .collect();
            for id in stale {
                if let Some(child_node) = self.disclosure_toggles.remove(&id) {
                    cx.tree.remove_node(child_node);
                }
            }

            let disclosure_constraints =
                Constraints::tight(Size::new(TREE_CONTROL_WIDTH, row_height));

            for (i, vr) in self.visible_rows.iter().enumerate() {
                if !eligible_ids.contains(&vr.node_id) {
                    continue;
                }
                let node_id = vr.node_id;

                let child_node = if let Some(&existing) = self.disclosure_toggles.get(&node_id) {
                    // Sync expanded state from HTS projection — HTS is
                    // sole topology authority; widget mirrors.
                    if let Some(n) = cx.tree.node_mut(existing) {
                        if let Some(dt) = n.widget.as_any_mut().downcast_mut::<DisclosureToggle>() {
                            dt.set_expanded(vr.expanded);
                        }
                    }
                    existing
                } else {
                    // Create new toggle. Callback routes the click
                    // through the intent funnel — SPEC §12.1
                    // INV-PE-INTENT-FUNNEL: the permission gate must
                    // run for tree topology mutations. Captures
                    // `node_id` by value (Copy) — no aliasing into
                    // per-row state. `row_index` is resolved at
                    // callback time, NOT at mount time, because rows
                    // above this one may have expanded or collapsed
                    // between mount and click, shifting the index.
                    let core_rc = self.core.clone();
                    let dt = DisclosureToggle::new(vr.expanded).on_toggle(move || {
                        let row_index_opt = core_rc.borrow().cms.hts().index_of(node_id);
                        if let Some(row_index) = row_index_opt {
                            core_rc.borrow_mut().dispatch_intent(PEIntent::Tree(
                                TreeIntent::ToggleExpand { row_index },
                            ));
                        }
                    });
                    // Key encoding: disclosure tag = bit 0 = 0
                    // (`node_id << 1`). Cell-editor pool uses bit 0 = 1
                    // (`cell_widget_key` — node_id high bits, column
                    // index mid bits, tag bit 0 = 1). The opposing tag
                    // bits make the two pools structurally disjoint, so
                    // no key collision is possible at any node_id range.
                    //
                    // SPEC §7.3 historically specified both pools with
                    // tag = 1, which produced real collisions at
                    // `node_id_d == (node_id_c << 15) | col` (triggered
                    // by any PE with node_ids ≥ 2^15). This implementation
                    // fixes the bug; SPEC text amendment pending (META).
                    let key = Some(WidgetKey::U64(node_id << 1));
                    let child = cx.tree.add_child(self_node_id, Box::new(dt), key, 0);
                    self.disclosure_toggles.insert(node_id, child);
                    child
                };

                cx.layout_child(child_node, disclosure_constraints);

                // Position in content-local coords. Tree column slot's
                // origin + depth indent + horizontal centering inside
                // TREE_INDENT_STEP. Y is `(first_sorted + i) * row_height`
                // (content-local, the ScrollNode applies scroll offset
                // at paint time).
                let indent = vr.depth as f32 * TREE_INDENT_STEP;
                let bx = tree_slot_x + indent + (TREE_INDENT_STEP - TREE_CONTROL_WIDTH) * 0.5;
                let by = (self.first_sorted + i) as f32 * row_height;
                cx.set_child_rect(
                    child_node,
                    RectF::new(bx, by, TREE_CONTROL_WIDTH, row_height),
                );
            }
        } else {
            // Tree column not registered in body_slots yet (partial
            // setup before Phase O composes PE). Drain any toggles that
            // somehow accumulated; nothing to mount.
            for (_, child_node) in self.disclosure_toggles.drain() {
                cx.tree.remove_node(child_node);
            }
        }

        // SPEC §14.2 step 5: always_mounted_editors reconciliation (Bool
        // cells). SPEC §6.2: Bool cells get an always-mounted Checkbox
        // child. The toggle callback emits an EditIntent::Commit through
        // dispatch_intent — INV-PE-INTENT-FUNNEL. Bool is the ONLY
        // always-mounted variant; all other editable variants mount on
        // demand via the edit session (§6.1, reconciled in B6).
        //
        // Eligibility: cell exists AND value is Bool AND `cell.editable`
        // AND `permission_check(Edit)` permits. Data source is captured
        // via Rc clone so per-cell `cell()` lookups happen outside the
        // long-lived core borrow.
        let core_b5 = self.core.borrow();
        let data_source = core_b5.data_source.clone();
        let value_col_ids: Vec<ColumnId> = core_b5.value_column_ids.clone();
        let column_kinds_b5: HashMap<ColumnId, ColumnKind> = core_b5.column_kinds.clone();
        let body_slots_b5: Vec<_> = core_b5.cms.hts().column_layout().body_slots().collect();
        drop(core_b5);

        // Eligibility list: tuple shape
        // (visible_row_index, node_id, column_id, column_index, current_bool).
        let eligible_bool_cells: Vec<(usize, u64, ColumnId, usize, bool)> =
            if let Some(ds) = data_source.as_ref() {
                let ds_ref = ds.borrow();
                let mut v = Vec::new();
                for (vi, vr) in self.visible_rows.iter().enumerate() {
                    for (col_idx, &col_id) in value_col_ids.iter().enumerate() {
                        if column_kinds_b5.get(&col_id) != Some(&ColumnKind::Data) {
                            continue;
                        }
                        let cell = match ds_ref.cell(vr.node_id, col_id) {
                            Some(c) => c,
                            None => continue,
                        };
                        let current_bool = match cell.value {
                            PropertyValue::Bool(b) => b,
                            _ => continue,
                        };
                        if !cell.editable {
                            continue;
                        }
                        let perm = ds_ref.permission_check(PermissionQuery {
                            row_id: vr.node_id,
                            column_index: Some(col_idx),
                            action: PermissionAction::Edit,
                        });
                        if matches!(perm, PermissionResult::Deny) {
                            continue;
                        }
                        v.push((vi, vr.node_id, col_id, col_idx, current_bool));
                    }
                }
                v
            } else {
                Vec::new()
            };

        let eligible_bool_keys: HashSet<(u64, ColumnId)> = eligible_bool_cells
            .iter()
            .map(|(_, n, c, _, _)| (*n, *c))
            .collect();

        // Remove stale (in pool but no longer eligible).
        let stale_bool: Vec<(u64, ColumnId)> = self
            .always_mounted_editors
            .keys()
            .filter(|key| !eligible_bool_keys.contains(key))
            .copied()
            .collect();
        for key in stale_bool {
            if let Some(child_node) = self.always_mounted_editors.remove(&key) {
                cx.tree.remove_node(child_node);
            }
        }

        // Mount / sync each eligible cell.
        let checkbox_size = cx.theme.geometry.checkbox.size;
        let cell_text_padding = cx.theme.list_geom.padding_x;
        let checkbox_constraints = Constraints::tight(Size::new(checkbox_size, row_height));

        for (vi, node_id, col_id, col_idx, current_bool) in eligible_bool_cells {
            let key_pair = (node_id, col_id);
            let child_node = if let Some(&existing) = self.always_mounted_editors.get(&key_pair) {
                // Sync state from the cell value. `set_checked` does NOT
                // fire `on_toggle_changed` (CHECKBOX-EXT) — avoids the
                // commit re-entrancy loop on revision-driven mirror.
                if let Some(n) = cx.tree.node_mut(existing) {
                    if let Some(cb) = n.widget.as_any_mut().downcast_mut::<Checkbox>() {
                        if cb.is_checked() != current_bool {
                            cb.set_checked(current_bool);
                        }
                    }
                }
                existing
            } else {
                let core_rc = self.core.clone();
                let captured_col_id = col_id;
                let cb = Checkbox::checked(current_bool).on_toggle_changed(move |new_val| {
                    // INV-PE-INTENT-FUNNEL: route through dispatch_intent.
                    // The gate runs permission_check then
                    // apply_edit_intent::Commit calls commit_cell on
                    // the data source.
                    let intent = PEIntent::Edit(EditIntent::Commit {
                        row_id: node_id,
                        column_id: captured_col_id,
                        new_value: PropertyValue::Bool(new_val),
                    });
                    core_rc.borrow_mut().dispatch_intent(intent);
                });
                // SPEC §7.3 cell_widget_key: tag bit 0 = 1; node_id high
                // 48 bits in bits 16-63; column_index 15 bits in bits 1-15.
                // Disjoint from disclosure (`node_id << 1`, tag bit 0 = 0)
                // per SPEC-7.3-FIX.
                let key_u64 = ((node_id & 0x0000_FFFF_FFFF_FFFF) << 16)
                    | ((col_idx as u64 & 0x7FFF) << 1)
                    | 1;
                let key = Some(WidgetKey::U64(key_u64));
                let child = cx.tree.add_child(self_node_id, Box::new(cb), key, 0);
                self.always_mounted_editors.insert(key_pair, child);
                child
            };

            cx.layout_child(child_node, checkbox_constraints);

            // Position: cell leading edge + text_padding, centered
            // vertically. Slot lookup is unconditional — eligibility was
            // derived from value_col_ids ∩ ColumnKind::Data, so the slot
            // must exist (else there's a column-registration mismatch).
            if let Some(slot) = body_slots_b5.iter().find(|s| s.column_id == col_id) {
                let cb_x = slot.x + cell_text_padding;
                let cy_offset = (row_height - checkbox_size) / 2.0;
                let by = (self.first_sorted + vi) as f32 * row_height + cy_offset;
                cx.set_child_rect(
                    child_node,
                    RectF::new(cb_x, by, checkbox_size, checkbox_size),
                );
            }
        }

        // SPEC §14.2 step 6: edit-session editor reconciliation. SPEC §6.3:
        // the edit-session editor is mount-on-demand; one editor active
        // at a time (INV-PE-SINGLE-EDIT). Body observes `core.edit_session`
        // and transitions its `current_edit_node` accordingly.
        //
        // State machine:
        //   edit_session None  + current_edit_node None  → no-op.
        //   edit_session None  + current_edit_node Some → unmount.
        //   edit_session Some + current_edit_node None  → mount.
        //   edit_session Some + current_edit_node Some → reposition only.
        //
        // Change-cell ("session X ends, session Y begins") spans TWO
        // layout passes — INV-PE-SINGLE-EDIT forces the caller (B7 / O3)
        // to clear the old session before issuing Begin for the new
        // cell.

        let core_b6 = self.core.borrow();
        let value_col_ids_b6: Vec<ColumnId> = core_b6.value_column_ids.clone();
        let body_slots_b6: Vec<_> = core_b6.cms.hts().column_layout().body_slots().collect();
        let session_snapshot: Option<(u64, ColumnId)> = core_b6
            .edit_session
            .as_ref()
            .map(|s| (s.row_id, s.column_id));
        drop(core_b6);

        // Step 6a: mount / unmount transition.
        if session_snapshot.is_none() {
            if let Some(node) = self.current_edit_node.take() {
                cx.tree.remove_node(node);
                // Paired with current_edit_node — clear in the same layout
                // step that removes the editor child. Body's paint reads
                // this field to decide `is_edit_cell` (tree truth, not
                // state truth) — see the field doc comment.
                self.current_edit_cell = None;
            }
        } else if self.current_edit_node.is_none() {
            let (row_id, column_id) = session_snapshot.unwrap();

            // Read initial cell value via a short borrow. PropertyValue
            // is cloneable; we clone out so the data source borrow ends
            // before mounting (which uses self.core for the closure).
            let initial_value: Option<PropertyValue> = self
                .core
                .borrow()
                .data_source
                .as_ref()
                .and_then(|ds| ds.borrow().cell(row_id, column_id).map(|c| c.value));

            if let Some(initial_value) = initial_value {
                let core_rc = self.core.clone();
                let captured_row_id = row_id;
                let captured_col_id = column_id;
                let on_exit: Box<dyn Fn(EditExitReason, Option<PropertyValue>)> =
                    Box::new(move |reason, value| {
                        // Route the editor's exit signal through the
                        // intent funnel — INV-PE-INTENT-FUNNEL.
                        let intent = match (reason, value) {
                            (EditExitReason::Commit, Some(v)) => {
                                Some(PEIntent::Edit(EditIntent::Commit {
                                    row_id: captured_row_id,
                                    column_id: captured_col_id,
                                    new_value: v,
                                }))
                            }
                            (EditExitReason::Cancel | EditExitReason::ForcedCancel, _) => {
                                Some(PEIntent::Edit(EditIntent::Cancel {
                                    row_id: captured_row_id,
                                    column_id: captured_col_id,
                                }))
                            }
                            (EditExitReason::CommitAndAdvance { direction }, Some(v)) => {
                                Some(PEIntent::Edit(EditIntent::CommitAndAdvance {
                                    row_id: captured_row_id,
                                    column_id: captured_col_id,
                                    new_value: v,
                                    direction,
                                }))
                            }
                            // (Commit, None) and (CommitAndAdvance, None):
                            // editor signaled commit with no value → drop.
                            _ => None,
                        };
                        if let Some(intent) = intent {
                            core_rc.borrow_mut().dispatch_intent(intent);
                        }
                    });

                let widget = create_edit_widget(&initial_value, (row_id, column_id), on_exit);

                // SPEC §7.3 cell_widget_key (same encoding as B5 — tag
                // bit 0 = 1, node_id high bits, column_index mid bits).
                let col_idx = value_col_ids_b6
                    .iter()
                    .position(|&id| id == column_id)
                    .unwrap_or(0);
                let key_u64 =
                    ((row_id & 0x0000_FFFF_FFFF_FFFF) << 16) | ((col_idx as u64 & 0x7FFF) << 1) | 1;
                let key = Some(WidgetKey::U64(key_u64));
                let child = cx.tree.add_child(self_node_id, widget, key, 0);
                self.current_edit_node = Some(child);
                self.current_edit_cell = Some((row_id, column_id));

                // Populate the session's editor identity fields. SPEC
                // §8.1: `editor_node_id` is read by Body's next-pass
                // reconciliation; `child_widget_id` is read by Phase O /
                // B7 for keyboard event routing into the editor.
                let widget_id = cx.tree.widget_id_for_node(child);
                if let Some(session) = self.core.borrow_mut().edit_session.as_mut() {
                    session.editor_node_id = Some(child);
                    session.child_widget_id = widget_id;
                }

                // SPEC-HAL-328 §3.1 deferred-focus mechanism. The editor
                // was mounted this layout pass; request framework focus +
                // capture for it post-layout so KeyboardAuthorityMode
                // transitions Navigation → Capture immediately on edit-mode
                // entry. Without this, the editor mounts visually but
                // framework keyboard mode stays in Navigation — keys leak
                // to PE Outer's row navigation regardless of which gesture
                // (DoubleClick / 'i' / Enter on the row) triggered the edit.
                //
                // Same mechanism PE Outer uses via LayoutContext::defer_focus_to_self
                // (widget/mod.rs:122-132); for the editor child, Body sets
                // the field directly because `current_node` is Body's own
                // node, not the editor's.
                //
                // The framework's post-layout handler (app.rs `deferred_focus`
                // consumer) calls request_focus_for_widget then
                // enter_capture_for_widget (the latter conditional on
                // editor's `capture_eligible()`). All PE v2 editor types
                // (TextField, ColorPickerField, KeybindEditor, ComboBox)
                // return `true` for capture_eligible.
                cx.tree.deferred_focus = Some(child);
            }
        }

        // Step 6b: position the active editor (whether just-mounted or
        // persisted from previous pass). Editor occupies the full cell
        // rect — slot.width × row_height at (slot.x, row top). If the
        // row scrolled out of view (no entry in visible_rows), the
        // editor stays in the tree but isn't laid out this pass; when
        // the row scrolls back in, it gets repositioned. Active session
        // is NOT cancelled by scroll (SPEC §11.2).
        if let Some(editor_node) = self.current_edit_node {
            if let Some((row_id, column_id)) = session_snapshot {
                let vi = self.visible_rows.iter().position(|vr| vr.node_id == row_id);
                let slot = body_slots_b6.iter().find(|s| s.column_id == column_id);
                if let (Some(vi), Some(slot)) = (vi, slot) {
                    let editor_constraints = Constraints::tight(Size::new(slot.width, row_height));
                    cx.layout_child(editor_node, editor_constraints);
                    let by = (self.first_sorted + vi) as f32 * row_height;
                    cx.set_child_rect(editor_node, RectF::new(slot.x, by, slot.width, row_height));
                }
            }
        }

        // SPEC §14.2 step 7: tree_col_clip in widget-local coordinates.
        // Height = content_height (not viewport) because the clip lives
        // inside ScrollArea's ScrollNode and must cover the full Y range;
        // the batcher intersects with ScrollArea's viewport clip. None if
        // the tree column has not been registered yet — Phase O guards
        // this in production composition; safe-empty during partial setup.
        self.tree_col_clip = tree_slot_geom.map(|(x, w)| RectF::new(x, 0.0, w, content_height));

        // SPEC §14.2 step 8: return LayoutResult — size is viewport-
        // constrained; content_size is total extent for ScrollArea's
        // scroll domain.
        let size = Size::new(available_width, available_height);
        let content_size = Size::new(content_width, content_height);
        LayoutResult::new(size, content_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let theme = cx.theme;
        let font_size = theme.typography.font_size;
        let sf = cx.scale_factor;

        // Full content width for row backgrounds — spans the entire
        // scrollable extent (not just the viewport). Resolved before the
        // early-empty return so the default background paints even when
        // there are no visible rows.
        let content_width = self.core.borrow().cms.hts().column_layout().total_width();
        let row_bg_width = content_width.max(rect.width);

        // SPEC §14.3 pass 1: default row background at LAYER_CONTENT − 2.
        // Underlies all per-row passes; height covers the full content
        // extent (or viewport, whichever is larger) so empty space below
        // visible rows still gets the body's neutral background.
        cx.scene.push_rect(
            RectF::new(
                rect.x,
                rect.y,
                row_bg_width,
                self.content_height.max(rect.height),
            ),
            theme.colors.list.row_background,
            LAYER_CONTENT - 1,
            None,
        );

        if self.visible_rows.is_empty() {
            return;
        }

        // --- State extraction (one borrow, drop) ---
        // Per-visible-row queries (is_section, is_selected, is_focused)
        // are precomputed under the borrow so paint loops below don't
        // re-enter the RefCell.
        let core = self.core.borrow();
        let row_height = core.cms.hts().row_height();
        let tree_col_id = core.tree_column_id;
        let slots: Vec<_> = core.cms.hts().column_layout().body_slots().collect();
        let focused = core.focused;
        let row_meta: Vec<(PropertyNodeKind, bool, bool)> = self
            .visible_rows
            .iter()
            .map(|vr| {
                // Archetype is canonical here — paint sites derive both
                // the "is this a band?" predicate and the "which band
                // color?" choice from `kind`. Default to Data when the
                // row is absent from property_nodes (data not yet
                // loaded or stale id).
                let kind = core
                    .property_nodes
                    .get(&vr.node_id)
                    .map_or(PropertyNodeKind::Data, |n| n.kind);
                let is_selected = core.selection.is_selected(vr.node_id);
                let is_focused = core.selection.is_focused(vr.node_id);
                (kind, is_selected, is_focused)
            })
            .collect();
        // Snapshot `hovered_row` here (rather than only in the B3b
        // second-borrow block below) so pass 2 can paint
        // `band_hover_overlay` on the matching band row. T6 introduced
        // `hovered_row` as the whole-band hover signal, distinct from
        // per-cell `hovered_cell` (the latter snapshots in the B3b
        // block below for Data-row cell hover paint).
        let hovered_band_row = core.hovered_row;
        drop(core);

        let base_x = rect.x;
        let snapped_y = snap_to_physical(rect.y, sf);
        let first_sorted = self.first_sorted;
        // INV: canonical row-Y derivation. Every per-row primitive uses
        // this — no per-pass drift, no visible-index-only variant.
        let row_y_abs = |vi: usize| -> f32 { snapped_y + (first_sorted + vi) as f32 * row_height };

        let list_colors = &theme.colors.list;
        let tree_slot = slots
            .iter()
            .find(|s| Some(s.column_id) == tree_col_id)
            .copied();

        // SPEC-HAL-260A §14.3 pass 2: per-row archetype paint. The only
        // structural row-level fork in the paint pipeline
        // (INV-CELL-PAINT-UNIFORM, §9.1). Bands paint their full content
        // here — background, overlays, AND label — and skip pass 4
        // (the per-cell loop, Data rows only). Data rows paint only the
        // selection background here; their tree-cell label and Data-cell
        // content live in pass 4.
        //
        //  - Section    → `header_background` (prominent band) +
        //                 band label (full-band-width clip).
        //  - SubSection → `subheader_background` (subordinate band) +
        //                 band label (full-band-width clip).
        //  - Data       → `row_selected[_inactive]` when selected;
        //                 otherwise no paint (default row_background
        //                 from pass 1 shows through).
        //
        // Band overlays layered on top of the base band color at the
        // same Z (LAYER_CONTENT - 1), insertion order:
        //
        //  - `band_hover_overlay` when the pointer hovers the band
        //    (whole-band hover keyed by `core.hovered_row`, T6).
        //  - `band_focused_overlay` when PE focus is on this band
        //    (`PeFocus::Band` row matches `selection.focus_key`) AND
        //    PE Outer has focus. Distinct from data-row selection
        //    blue: bands use monochrome modulation per the band-paint
        //    feedback design (§5.5.1).
        //
        // INV-PE-CELL-FOCUS-ONLY (§9.1): no row-spanning cell focus
        // border. Cell focus is the per-cell border in pass 4c
        // (LAYER_FOCUS); bands have no per-cell focus — their
        // `focused_overlay` IS the active-state indicator.
        let hovered_row: Option<u64> = hovered_band_row;
        for (i, vr) in self.visible_rows.iter().enumerate() {
            let (kind, is_selected, is_focused_row) = row_meta[i];
            let row_y = row_y_abs(i);
            let row_rect = RectF::new(base_x, row_y, row_bg_width, row_height);
            let row_id = vr.node_id;

            match kind {
                PropertyNodeKind::Section => {
                    cx.scene.push_rect(
                        row_rect,
                        list_colors.header_background,
                        LAYER_CONTENT - 1,
                        None,
                    );
                    if hovered_row == Some(row_id) {
                        cx.scene.push_rect(
                            row_rect,
                            list_colors.band_hover_overlay,
                            LAYER_CONTENT - 1,
                            None,
                        );
                    }
                    if is_focused_row && focused {
                        cx.scene.push_rect(
                            row_rect,
                            list_colors.band_focused_overlay,
                            LAYER_CONTENT - 1,
                            None,
                        );
                    }
                }
                PropertyNodeKind::SubSection => {
                    cx.scene.push_rect(
                        row_rect,
                        list_colors.subheader_background,
                        LAYER_CONTENT - 1,
                        None,
                    );
                    if hovered_row == Some(row_id) {
                        cx.scene.push_rect(
                            row_rect,
                            list_colors.band_hover_overlay,
                            LAYER_CONTENT - 1,
                            None,
                        );
                    }
                    if is_focused_row && focused {
                        cx.scene.push_rect(
                            row_rect,
                            list_colors.band_focused_overlay,
                            LAYER_CONTENT - 1,
                            None,
                        );
                    }
                }
                PropertyNodeKind::Data => {
                    if is_selected {
                        let sel_color = if focused {
                            list_colors.row_selected
                        } else {
                            list_colors.row_selected_inactive
                        };
                        cx.scene
                            .push_rect(row_rect, sel_color, LAYER_CONTENT - 1, None);
                    }
                    // Data-row focus overlay — whole-row signal for
                    // keyboard-navigation orientation. Painted only when
                    // the row holds PE focus AND PE Outer has focus
                    // (matches `band_focused_overlay` gating). Layered
                    // after the selection bg at the same Z so the
                    // overlay modulates both selected and unselected
                    // focused rows in insertion order. Pairs with the
                    // per-cell focus border at pass 4c — the overlay
                    // is the row-axis signal, the cell border is the
                    // column-axis signal.
                    if is_focused_row && focused {
                        cx.scene.push_rect(
                            row_rect,
                            list_colors.row_focused_overlay,
                            LAYER_CONTENT - 1,
                            None,
                        );
                    }
                }
            }

            // SPEC-HAL-260A §14.3 pass 2: band label. Folded into the
            // same iteration as background + overlays so Section /
            // SubSection rows are fully painted in pass 2 and skip
            // pass 4 entirely. Full-band-width clip — the band reads
            // as a continuous strip with no truncation at the
            // tree-column edge. Bands are not selectable per §5.5.1,
            // so the label color is always `list_colors.text`.
            if matches!(
                kind,
                PropertyNodeKind::Section | PropertyNodeKind::SubSection
            ) {
                if let Some(ts) = tree_slot {
                    let tree_col_x = snap_to_physical(base_x + ts.x, sf);
                    let label_clip_w = (row_bg_width - (tree_col_x - base_x)).max(0.0);
                    let label_rect = RectF::new(tree_col_x, row_y, label_clip_w, row_height);
                    cx.scene.begin_clip(label_rect, None);
                    let indent = vr.depth as f32 * TREE_INDENT_STEP;
                    let text_x =
                        tree_col_x + indent + TREE_CONTROL_WIDTH + theme.list_geom.padding_x;
                    let max_w =
                        label_clip_w - indent - TREE_CONTROL_WIDTH - theme.list_geom.padding_x;
                    if max_w > 0.0 && !vr.label.is_empty() {
                        let run = cx.text_engine.shape(&vr.label, font_size);
                        let metrics = cx.text_engine.font_metrics(font_size);
                        let baseline_y = row_y
                            + compute_control_text_baseline_y(
                                row_height,
                                metrics.ascent,
                                metrics.descent,
                                theme.typography.baseline_offset,
                            );
                        let text_y = baseline_y - metrics.ascent;
                        cx.text_engine
                            .draw(&run, text_x, text_y, list_colors.text, cx.scene);
                    }
                    cx.scene.end_clip();
                }
            }
        }

        // ====================================================================
        // SPEC-HAL-260A §14.3 pass 4: unified per-cell loop (Data rows
        // only). Passes 5 + 6: column separators (subtle / hovered+active).
        //
        // Second borrow scoped to pass-4 reads. `data_source` is cloned
        // (Rc clone — cheap) so per-cell `cell()` lookups happen without
        // holding the core borrow.
        // ====================================================================
        // Hold `core` across the per-cell loop: paint reads cell content
        // from `core.cms.realized_cell_values` and that borrow must remain
        // live for the duration of the read loop. Paint is `&self`, so
        // no mutable re-borrow exists in this scope.
        let core = self.core.borrow();
        let column_kinds: HashMap<ColumnId, ColumnKind> = core.column_kinds.clone();
        let focused_column = core.focus.col_id();
        let focus_key = core.selection.focused_key();
        let edit_session_cell = core
            .edit_session
            .as_ref()
            .map(|es| (es.row_id, es.column_id));
        let hovered_cell = core.hovered_cell;
        let hovered_sep = core.hovered_separator;
        let active_sep = core.active_resize_separator;
        let scroll_y = core.cms.hts().scroll_offset();
        let sep_slots: Vec<_> = core.cms.hts().column_layout().header_slots().collect();

        // SPEC-HAL-260A §14.3: cell text insets per cell-kind.
        //
        //  - Data-kind cells use `theme.geometry.text_field.padding_x` to
        //    match editor children mounted in the same cell rect
        //    (TextField, ComboBox embedded TextField, KeybindEditor).
        //    Aligning inline drawing to the editor-side inset eliminates
        //    the horizontal jump between display and edit states.
        //    Compact density: 3.0 (text_field).
        //  - Tree-kind cells use `theme.list_geom.padding_x` (6.0). No
        //    editor mounts in the tree column. The pass-2 band-label
        //    paint uses the same value for consistency.
        let data_text_padding = theme.geometry.text_field.padding_x;
        let tree_text_padding = theme.list_geom.padding_x;

        // --------------------------------------------------------------------
        // SPEC-HAL-260A §14.3 pass 4: unified per-cell loop (Data rows
        // only). Section / SubSection content is fully painted in pass 2.
        //
        // INV-CELL-PAINT-UNIFORM (§9.1) + FORBID-PE-COLUMN-ID-CARVE-OUT
        // (§9.2): iterates every column slot uniformly — no `continue`
        // on a specific ColumnId at this seam — and dispatches cell
        // content by the column's registered `ColumnKind` inside the
        // loop body. Hover (4a), kind-dispatched content (4b), and cell
        // focus border (4c) all live in the same iteration.
        //
        // Tree-kind sub-dispatch: today's `ColumnKind::NonData` has one
        // registered member (the tree column, identified by id-equality
        // INSIDE the kind branch — intra-kind disambiguation, not a
        // structural seam). Future NonData kinds (Indicator, Action, …)
        // dispatch alongside without restructuring the outer match.
        // --------------------------------------------------------------------
        for (i, vr) in self.visible_rows.iter().enumerate() {
            let (kind, is_selected, _is_focused) = row_meta[i];
            // Pass 4 is Data only — bands paint their full content in pass 2.
            if !matches!(kind, PropertyNodeKind::Data) {
                continue;
            }
            let row_y = row_y_abs(i);
            let row_id = vr.node_id;

            for slot in &slots {
                let cell_x = snap_to_physical(base_x + slot.x, sf);
                let col_sep_x = snap_to_physical(cell_x + slot.width - 1.0, sf);
                let cell_clip_w = (col_sep_x - cell_x).max(0.0);
                let cell_rect = RectF::new(cell_x, row_y, cell_clip_w, row_height);

                // 4a — hover overlay. Uniform across every cell-kind of
                // every Data row. The tree-cell hover gap (carve-out
                // before this refactor) closes here as a natural
                // consequence of the unified loop: pointer over the
                // tree-col cell sets `core.hovered_cell` to the tree
                // (row, col_id) pair, and this branch paints the overlay.
                if hovered_cell == Some((row_id, slot.column_id)) {
                    cx.scene
                        .push_rect(cell_rect, list_colors.row_hover, LAYER_CONTENT, None);
                }

                // Per-slot editor / Bool predicates. Hoisted from 4b's
                // Data-kind arm so 4c (cell focus border) can read
                // them for INV-PE-CELL-FOCUS-ONLY (§9.1) suppression:
                // when an editor child or the always-mounted Bool
                // Checkbox owns the cell, the child paints its own
                // focus ring (per SPEC-HAL-328 §12.3) and PE emits no
                // per-cell border to avoid stacking two indicators on
                // the same cell. `data_source.cell()` returns `None`
                // for non-Data columns, so both predicates are `false`
                // for the tree-kind slot — its focus border continues
                // to paint normally.
                //
                // INV-PE-TREE-DEFERRED gap: between a commit/cancel
                // event and the next layout pass that unmounts the
                // editor child, `edit_session_cell` reads `None` but
                // `current_edit_cell` still names the cell — and
                // `paint_node` will still recurse into the mounted
                // editor child. `is_edit_cell` OR's the two so both
                // inline content (4b's Data arm) AND the cell focus
                // border (4c) are suppressed for the entire gap.
                //
                // SPEC-PM-016-R1/R2: cell content read from the CMS
                // realized-cell cache populated by layout; never
                // re-queried from the source during paint.
                let cell_opt: Option<&Cell> = core.cms.realized_cell_value(row_id, slot.column_id);
                let is_edit_cell = edit_session_cell == Some((row_id, slot.column_id))
                    || self.current_edit_cell == Some((row_id, slot.column_id));
                let is_bool_cell =
                    matches!(cell_opt.map(|c| &c.value), Some(PropertyValue::Bool(_)));

                // 4b — cell content, dispatched on the column's
                // registered `ColumnKind`. The kind-dispatch seam.
                match column_kinds.get(&slot.column_id).copied() {
                    Some(ColumnKind::NonData) if Some(slot.column_id) == tree_col_id => {
                        // Tree-kind cell: depth indent + reserved
                        // TREE_CONTROL_WIDTH for the disclosure-toggle
                        // child widget + label clipped to the cell rect.
                        // The disclosure widget paints itself at the
                        // same X band; Body reserves the width here but
                        // does not render the indicator.
                        //
                        // SPEC-HAL-092 §8A: control text uses
                        // ascent+descent baseline so the label aligns
                        // vertically with editor children mounted in
                        // adjacent Data cells.
                        cx.scene.begin_clip(cell_rect, None);
                        let text_color = if is_selected {
                            list_colors.text_selected
                        } else {
                            list_colors.text
                        };
                        let indent = vr.depth as f32 * TREE_INDENT_STEP;
                        let text_x = cell_x + indent + TREE_CONTROL_WIDTH + tree_text_padding;
                        let max_w = cell_clip_w - indent - TREE_CONTROL_WIDTH - tree_text_padding;
                        if max_w > 0.0 && !vr.label.is_empty() {
                            let run = cx.text_engine.shape(&vr.label, font_size);
                            let metrics = cx.text_engine.font_metrics(font_size);
                            let baseline_y = row_y
                                + compute_control_text_baseline_y(
                                    row_height,
                                    metrics.ascent,
                                    metrics.descent,
                                    theme.typography.baseline_offset,
                                );
                            let text_y = baseline_y - metrics.ascent;
                            cx.text_engine
                                .draw(&run, text_x, text_y, text_color, cx.scene);
                        }
                        cx.scene.end_clip();
                    }
                    Some(ColumnKind::Data) => {
                        // Data-kind cell: optional color swatch + value
                        // display text + validation-error decoration on
                        // the editing cell. Inline paint is suppressed
                        // when the cell hosts an editor child or the
                        // always-mounted Bool Checkbox — the hoisted
                        // `is_edit_cell` / `is_bool_cell` predicates
                        // (see the per-slot preamble above the 4b
                        // match) gate both content here and the cell
                        // focus border at 4c.
                        if !is_edit_cell && !is_bool_cell {
                            if let Some(cell) = cell_opt {
                                cx.scene.begin_clip(cell_rect, None);

                                // Color swatch: small square at cell start,
                                // text offset right by swatch_size + gap.
                                let mut swatch_offset = 0.0_f32;
                                if let PropertyValue::Color(c) = &cell.value {
                                    let swatch_size = row_height - 6.0;
                                    let swatch_x = cell_x + data_text_padding;
                                    let swatch_y = row_y + (row_height - swatch_size) / 2.0;
                                    cx.scene.push_rect(
                                        RectF::new(swatch_x, swatch_y, swatch_size, swatch_size),
                                        *c,
                                        LAYER_CONTENT,
                                        None,
                                    );
                                    cx.scene.push_border_rect(
                                        RectF::new(swatch_x, swatch_y, swatch_size, swatch_size),
                                        theme.colors.borders.subtle,
                                        1.0,
                                        LAYER_CONTENT + 1,
                                        None,
                                    );
                                    swatch_offset = swatch_size + 4.0;
                                }

                                let display = cell.value.display_text();
                                if !display.is_empty() {
                                    let is_readonly = !cell.editable
                                        || matches!(cell.value, PropertyValue::ReadOnly(_));
                                    let value_color = if is_readonly {
                                        theme.colors.typography.secondary
                                    } else if is_selected {
                                        list_colors.text_selected
                                    } else {
                                        list_colors.text
                                    };
                                    let run = cx.text_engine.shape(&display, font_size);
                                    let metrics = cx.text_engine.font_metrics(font_size);
                                    let baseline_y = row_y
                                        + compute_control_text_baseline_y(
                                            row_height,
                                            metrics.ascent,
                                            metrics.descent,
                                            theme.typography.baseline_offset,
                                        );
                                    let text_y = baseline_y - metrics.ascent;
                                    let text_x = cell_x + data_text_padding + swatch_offset;
                                    cx.text_engine.draw(
                                        &run,
                                        text_x,
                                        text_y,
                                        value_color,
                                        cx.scene,
                                    );
                                }

                                cx.scene.end_clip();
                            }
                        }
                    }
                    Some(ColumnKind::NonData) | None => {
                        // Future NonData kinds (Indicator, Action, …)
                        // dispatch here when introduced. `None`: an
                        // unregistered column id — skipped silently.
                    }
                }

                // 4c — cell focus border at LAYER_FOCUS.
                // INV-PE-CELL-FOCUS-ONLY (§9.1): exactly one focus
                // indicator per cursor state. When the cell hosts an
                // editor child (`is_edit_cell`) or the always-mounted
                // Bool Checkbox (`is_bool_cell`), the child paints
                // its own focus ring per SPEC-HAL-328 §12.3 — PE
                // emits no per-cell border to avoid stacking two
                // indicators on the same cell. Otherwise: a single
                // cell-sized rectangle at the focused cell, both X
                // edges already snapped to physical pixel
                // (cell_x, col_sep_x). Tree-kind cells receive the
                // same indicator as Data-kind cells — the indicator
                // is kind-agnostic. Painted at LAYER_FOCUS which
                // renders above the column-separator passes
                // (LAYER_CONTENT + 1 / + 2) emitted later in this
                // paint pass, so the rectangle is unbroken regardless
                // of paint order.
                if Some(slot.column_id) == focused_column
                    && Some(row_id) == focus_key
                    && !is_edit_cell
                    && !is_bool_cell
                {
                    cx.scene.push_border_rect(
                        cell_rect,
                        theme.colors.borders.focus,
                        1.0,
                        LAYER_FOCUS,
                        None,
                    );
                }
            }
        }

        // --------------------------------------------------------------------
        // Column separators — SPEC-HAL-260A §14.3 passes 5 + 6.
        //
        // Two passes, both iterate inter-column slots (skip last — no
        // separator after the rightmost column). Pass 5 paints subtle 1px
        // separators at LAYER_CONTENT + 1 for non-hovered, non-active
        // columns. Pass 6 paints 2px focus / default separators at
        // LAYER_CONTENT + 2 for the active or hovered column.
        //
        // SPEC-PM-007: passes strictly above backgrounds to avoid
        // clip-hash ordering flicker.
        //
        // Separator X uses content-space snap; ScrollNode applies the
        // horizontal scroll offset. Y derived as rect.y + scroll_y so
        // separators always span the visible viewport regardless of
        // scroll position (TreeView / old PE pattern).
        //
        // SPEC §10.2: section rows are full-width strip headers with no
        // per-column content. The separator MUST skip their Y bands so
        // the strips read as continuous gray bands, not carved-up rows.
        // The layer-lifting alternative (paint section bg above
        // separators) is forbidden because DisclosureToggle paints at
        // LAYER_CONTENT and would be hidden by any section bg painted
        // higher than the separators. Geometry fix only.
        // --------------------------------------------------------------------
        {
            let inter_column_slots = &sep_slots[..sep_slots.len().saturating_sub(1)];

            // Build the Y segments to paint for each separator. Start
            // with the full viewport Y range, subtract section row Y
            // bands. visible_rows is in render order (top→bottom), so
            // section bands appear in Y-ascending order without sorting.
            //
            // No core publication. PE Outer's `hit_test_separator`
            // calls `core.is_section_at_body_y` which derives the same
            // predicate on demand from `hts` + `is_section_row`. Paint
            // and hit-test share the predicate primitives, not a
            // stored intermediate.
            let sep_y_start = rect.y + scroll_y;
            let sep_y_end = sep_y_start + rect.height;

            let section_bands: Vec<(f32, f32)> = self
                .visible_rows
                .iter()
                .enumerate()
                .filter(|(i, _)| {
                    matches!(
                        row_meta[*i].0,
                        PropertyNodeKind::Section | PropertyNodeKind::SubSection
                    )
                })
                .map(|(i, _)| {
                    let y = row_y_abs(i);
                    (y, y + row_height)
                })
                .collect();

            let mut sep_segments: Vec<(f32, f32)> = Vec::new();
            {
                let mut cursor = sep_y_start;
                for (band_start, band_end) in &section_bands {
                    if *band_end <= cursor {
                        continue; // section entirely above cursor (shouldn't
                        // happen given visible_rows order, but
                        // skip defensively)
                    }
                    if *band_start > cursor {
                        sep_segments.push((cursor, *band_start));
                    }
                    if *band_end > cursor {
                        cursor = *band_end;
                    }
                }
                if cursor < sep_y_end {
                    sep_segments.push((cursor, sep_y_end));
                }
            }

            for slot in inter_column_slots {
                let is_active = active_sep == Some(slot.column_id);
                let is_hovered = hovered_sep == Some(slot.column_id);
                if is_active || is_hovered {
                    continue;
                }
                let sep_x = snap_to_physical(base_x + slot.x + slot.width - 1.0, sf);
                for (seg_y, seg_end) in &sep_segments {
                    cx.scene.push_rect(
                        RectF::new(sep_x, *seg_y, 1.0, seg_end - seg_y),
                        theme.colors.borders.subtle,
                        LAYER_CONTENT + 1,
                        None,
                    );
                }
            }

            for slot in inter_column_slots {
                let is_active = active_sep == Some(slot.column_id);
                let is_hovered = hovered_sep == Some(slot.column_id);
                if !is_active && !is_hovered {
                    continue;
                }
                let sep_x = snap_to_physical(base_x + slot.x + slot.width - 1.0, sf);
                let (sep_w, sep_color) = if is_active {
                    (2.0, theme.colors.borders.focus)
                } else {
                    (2.0, theme.colors.borders.default)
                };
                for (seg_y, seg_end) in &sep_segments {
                    cx.scene.push_rect(
                        RectF::new(sep_x, *seg_y, sep_w, seg_end - seg_y),
                        sep_color,
                        LAYER_CONTENT + 2,
                        None,
                    );
                }
            }
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Phase filter: Target-only for non-drag events. During an active
        // drag, the pointer is captured by this widget and Move/Up arrive
        // in Capture phase — those must pass through too. B7c will add
        // DoubleClick (Target-only).
        let drag_active = self.core.borrow().selection_drag_active;
        if phase != EventPhase::Target && !(drag_active && phase == EventPhase::Capture) {
            return false;
        }

        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }
                    let Some(rect) = cx.widget_global_rect() else {
                        return false;
                    };
                    let local_x = pe.global_pos.0 - rect.x;

                    // INV-RESIZE-ARM-FORWARDING: clicks on column
                    // separators bubble to outer/header for resize arming.
                    if self.is_on_separator(local_x) {
                        return false;
                    }

                    let local_y = pe.global_pos.1 - rect.y;
                    let vi = match self.hit_test_row(local_y) {
                        Some(vi) => vi,
                        None => return false,
                    };
                    let node_id = self.visible_rows[vi].node_id;

                    // SPEC-HAL-331 §6.2 click-routing precedence rule.
                    // Compute cell hit once; reused by both the precedence
                    // check below and the plain-click branch's column
                    // dispatch (which previously called hit_test_cell at
                    // line 1115 — that call is removed in this edit).
                    let cell_hit = self.hit_test_cell(local_x, local_y);

                    // INV-331-7: cells in edit state suppress PE Body's
                    // pointer dispatch on their bounds. Read the session
                    // snapshot under a short borrow so the cross-cell
                    // Cancel below can take a fresh borrow_mut without
                    // aliasing.
                    let edit_session_snapshot = self
                        .core
                        .borrow()
                        .edit_session
                        .as_ref()
                        .map(|s| (s.row_id, s.column_id));
                    if let Some((sess_row, sess_col)) = edit_session_snapshot {
                        let same_cell = cell_hit
                            .map(|(r, c)| r == sess_row && c == sess_col)
                            .unwrap_or(false);
                        if same_cell {
                            // INV-331-7: editor owns clicks on its own
                            // bounds. The event was already delivered to
                            // the editor child (deeper hit target) before
                            // bubbling here; PE Body emits nothing.
                            return false;
                        }
                        // Cross-cell click while edit_session active.
                        // INV-PE-SINGLE-EDIT (body.rs:550-553) requires
                        // the active session to be cleared before any
                        // new-cell Selection / Edit dispatch. SPEC-HAL-260A
                        // §11 click_elsewhere_disposition is hardcoded to
                        // Cancel here pending force_commit infrastructure
                        // (SPEC-HAL-331 followup task).
                        self.core.borrow_mut().dispatch_intent(PEIntent::Edit(
                            EditIntent::Cancel {
                                row_id: sess_row,
                                column_id: sess_col,
                            },
                        ));
                    }

                    if pe.modifiers.shift {
                        // Shift+Click: arm a drag session. Selection
                        // dispatches on PointerUp (DragEnd if the pointer
                        // moved to a different row, ExtendTo otherwise —
                        // mirrors ListView's action_extend_to_row pattern).
                        let mut core = self.core.borrow_mut();
                        core.selection_drag_anchor = Some(node_id);
                        core.selection_drag_active = true;
                        core.selection_drag_did_extend = false;
                        drop(core);
                        cx.capture_pointer(PointerButton::Primary);
                    } else {
                        // Plain or Ctrl/Meta click. Clear any prior drag
                        // state (defensive — should already be clear),
                        // then dispatch Select or Toggle through the
                        // intent funnel (INV-PE-INTENT-FUNNEL — the
                        // permission gate runs first).
                        let action = if pe.modifiers.ctrl || pe.modifiers.meta {
                            OrderedSelectionAction::Toggle { key: node_id }
                        } else {
                            OrderedSelectionAction::Select { key: node_id }
                        };

                        // SPEC-HAL-260A INV-CELL-2 (pointer pathway):
                        // pointer clicks are row-axis focus changes; the
                        // invariant requires that after any such change,
                        // `focused_column` is a member of
                        // `navigable_columns_for_row(new_row)`. Identify
                        // the clicked column via `hit_test_cell` BEFORE
                        // taking the `core.borrow_mut()` below, so the
                        // internal `core.borrow()` inside `hit_test_cell`
                        // does not conflict with the outer mut borrow.
                        // The cached `local_x` / `local_y` here are the
                        // same viewport-local coordinates already
                        // computed for `hit_test_row` (lines 1060, 1068).
                        // Cell hit-test returning None (click landed in
                        // horizontal gap past the last column) leaves
                        // `focused_column` at whatever it was — matches
                        // the keyboard pathway's "no change when no
                        // navigable target" behavior.
                        let cell_col = cell_hit.map(|(_, c)| c);

                        let mut core = self.core.borrow_mut();
                        core.selection_drag_anchor = None;
                        core.selection_drag_active = false;
                        core.selection_drag_did_extend = false;
                        core.dispatch_intent(PEIntent::Selection(action));
                        if let Some(column_id) = cell_col {
                            core.dispatch_intent(PEIntent::Column(ColumnIntent::To { column_id }));
                        }
                        drop(core);
                        cx.invalidate_layout();
                    }
                    true
                }
                PointerEventKind::Move => {
                    // Drag-active: route to drag-extend. Otherwise: hover
                    // routing (B7a).
                    let (move_drag_active, anchor_opt) = {
                        let core = self.core.borrow();
                        (core.selection_drag_active, core.selection_drag_anchor)
                    };

                    if move_drag_active {
                        let anchor = match anchor_opt {
                            Some(a) => a,
                            None => return false,
                        };
                        let Some(rect) = cx.widget_global_rect() else {
                            return false;
                        };
                        let local_y = pe.global_pos.1 - rect.y;
                        if let Some(vi) = self.hit_test_row(local_y) {
                            let current_id = self.visible_rows[vi].node_id;
                            // Only dispatch when pointer reaches a row
                            // different from the anchor.
                            if current_id != anchor {
                                let mut core = self.core.borrow_mut();
                                core.selection_drag_did_extend = true;
                                core.dispatch_intent(PEIntent::Selection(
                                    OrderedSelectionAction::DragSelect {
                                        anchor,
                                        current: current_id,
                                    },
                                ));
                                drop(core);
                                cx.invalidate_layout();
                            }
                        }
                        true
                    } else {
                        // B7a hover routing. Resolves the pointer to at
                        // most one signal — `hovered_cell` for Data-row
                        // cell hits, `hovered_row` for whole-band hits
                        // on Section / SubSection rows. Mutually
                        // exclusive: each PointerMove sets one and
                        // clears the other, so paint never sees both
                        // signals active.
                        let Some(rect) = cx.widget_global_rect() else {
                            return false;
                        };
                        let local_x = pe.global_pos.0 - rect.x;
                        let local_y = pe.global_pos.1 - rect.y;

                        let (new_hovered_cell, new_hovered_row) = {
                            let cell_hit = self.hit_test_cell(local_x, local_y);
                            if cell_hit.is_some() {
                                (cell_hit, None)
                            } else if let Some(vi) = self.hit_test_row(local_y) {
                                let node_id = self.visible_rows[vi].node_id;
                                let is_band = self.core.borrow().is_section_row(node_id);
                                if is_band {
                                    (None, Some(node_id))
                                } else {
                                    (None, None)
                                }
                            } else {
                                (None, None)
                            }
                        };

                        let mut core = self.core.borrow_mut();
                        if core.hovered_cell != new_hovered_cell
                            || core.hovered_row != new_hovered_row
                        {
                            core.hovered_cell = new_hovered_cell;
                            core.hovered_row = new_hovered_row;
                            drop(core);
                            cx.invalidate_layout();
                        }
                        false
                    }
                }
                PointerEventKind::Up => {
                    if !drag_active {
                        return false;
                    }
                    let (did_extend, anchor_row) = {
                        let core = self.core.borrow();
                        (core.selection_drag_did_extend, core.selection_drag_anchor)
                    };

                    // Compute the terminal action:
                    //   did_extend → DragEnd (commit the drag-built range).
                    //   else (Shift+Click with no movement) → ExtendTo
                    //   (extend from existing anchor to clicked row).
                    let terminal = if did_extend {
                        Some(OrderedSelectionAction::DragEnd)
                    } else {
                        anchor_row.map(|key| OrderedSelectionAction::ExtendTo { key })
                    };

                    let mut core = self.core.borrow_mut();
                    core.selection_drag_anchor = None;
                    core.selection_drag_active = false;
                    core.selection_drag_did_extend = false;
                    if let Some(action) = terminal {
                        core.dispatch_intent(PEIntent::Selection(action));
                    }
                    drop(core);

                    cx.release_pointer();
                    cx.invalidate_layout();
                    true
                }
                PointerEventKind::DoubleClick => {
                    // SPEC §10.5: activation behavior. Forks on row
                    // archetype:
                    // - Band (Section / SubSection) + row has children
                    //   → ToggleExpand via the intent funnel. The
                    //   pointer's X position within the band is
                    //   irrelevant — bands activate as whole-row units.
                    // - Data + NonData column (tree column) + row has
                    //   children → ToggleExpand. Matches the band
                    //   behavior but localized to the tree-column area
                    //   on Data rows.
                    // - Data + Data column + cell editable + value not
                    //   Bool / ReadOnly → EditIntent::Begin through the
                    //   funnel. Permission gate runs; on accept,
                    //   apply_edit_intent::Begin sets edit_session and
                    //   B6's reconciliation mounts the editor next pass.
                    if phase != EventPhase::Target {
                        return false;
                    }
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }
                    let Some(rect) = cx.widget_global_rect() else {
                        return false;
                    };
                    let local_x = pe.global_pos.0 - rect.x;
                    if self.is_on_separator(local_x) {
                        return false;
                    }
                    let local_y = pe.global_pos.1 - rect.y;

                    // Resolve the row first. Bands activate as whole
                    // units (no column-level resolution needed); Data
                    // rows fall through to the cell-resolution path
                    // below.
                    let vi = match self.hit_test_row(local_y) {
                        Some(vi) => vi,
                        None => return false,
                    };
                    let node_id_row = self.visible_rows[vi].node_id;
                    let has_children_row = self.visible_rows[vi].has_children;
                    let is_band = self.core.borrow().is_section_row(node_id_row);

                    if is_band {
                        if !has_children_row {
                            return false;
                        }
                        let row_index_opt = self.core.borrow().cms.hts().index_of(node_id_row);
                        if let Some(row_index) = row_index_opt {
                            self.core.borrow_mut().dispatch_intent(PEIntent::Tree(
                                TreeIntent::ToggleExpand { row_index },
                            ));
                        }
                        cx.invalidate_layout();
                        return true;
                    }

                    // Data row: resolve to a specific cell for the
                    // tree-column-expand vs data-column-edit branch
                    // below.
                    let (node_id, col_id) = match self.hit_test_cell(local_x, local_y) {
                        Some(pair) => pair,
                        None => return false,
                    };

                    // SPEC-HAL-331 §6.2 / INV-331-7: DoubleClick on a cell
                    // in edit state is the editor's gesture (e.g. text
                    // field word-selection), not a re-trigger of
                    // edit-begin. PE Body suppresses.
                    //
                    // Different-cell DoubleClick during an active session
                    // is unreachable in practice — the preceding
                    // PointerDown already issued the cross-cell Cancel
                    // (see Edit 1) and apply_edit_intent::Cancel cleared
                    // edit_session before DoubleClick fires. Defensive
                    // guard remains in case the permission gate denies
                    // the Cancel: emit Cancel again so INV-PE-SINGLE-EDIT
                    // is not violated by the subsequent Begin dispatch
                    // below.
                    let edit_session_snapshot = self
                        .core
                        .borrow()
                        .edit_session
                        .as_ref()
                        .map(|s| (s.row_id, s.column_id));
                    if let Some((sess_row, sess_col)) = edit_session_snapshot {
                        if sess_row == node_id && sess_col == col_id {
                            return false;
                        }
                        self.core.borrow_mut().dispatch_intent(PEIntent::Edit(
                            EditIntent::Cancel {
                                row_id: sess_row,
                                column_id: sess_col,
                            },
                        ));
                    }

                    let has_children = self
                        .visible_rows
                        .iter()
                        .find(|vr| vr.node_id == node_id)
                        .map(|vr| vr.has_children)
                        .unwrap_or(false);
                    let column_kind = self.core.borrow().column_kinds.get(&col_id).copied();
                    match column_kind {
                        Some(ColumnKind::NonData) => {
                            if !has_children {
                                return false;
                            }
                            // INV-PE-INTENT-FUNNEL: route topology
                            // mutation through `dispatch_intent` so the
                            // permission gate (Tree action, no column)
                            // runs for tree-cell DoubleClick. Resolve
                            // node_id → row_index dynamically; if the
                            // row is no longer in the sorted set (stale
                            // hit-test result) the dispatch is skipped.
                            let row_index_opt = self.core.borrow().cms.hts().index_of(node_id);
                            if let Some(row_index) = row_index_opt {
                                self.core.borrow_mut().dispatch_intent(PEIntent::Tree(
                                    TreeIntent::ToggleExpand { row_index },
                                ));
                            }
                            cx.invalidate_layout();
                            true
                        }
                        Some(ColumnKind::Data) => {
                            // Determine eligibility: cell exists, is
                            // editable, value is not Bool (always-mounted
                            // Checkbox owns Bool toggle per §6.2) and not
                            // ReadOnly (structurally non-editable). The
                            // permission gate runs inside dispatch_intent;
                            // we do not pre-check it.
                            let editable_non_bool = {
                                let core = self.core.borrow();
                                let ds = core.data_source.clone();
                                drop(core);
                                ds.as_ref()
                                    .and_then(|ds| {
                                        ds.borrow().cell(node_id, col_id).map(|c| {
                                            c.editable
                                                && !matches!(
                                                    c.value,
                                                    PropertyValue::Bool(_)
                                                        | PropertyValue::ReadOnly(_)
                                                )
                                        })
                                    })
                                    .unwrap_or(false)
                            };
                            if !editable_non_bool {
                                return false;
                            }
                            self.core.borrow_mut().dispatch_intent(PEIntent::Edit(
                                EditIntent::Begin {
                                    row_id: node_id,
                                    column_id: col_id,
                                },
                            ));
                            cx.invalidate_layout();
                            true
                        }
                        None => false,
                    }
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// SPEC-PM-002 §10 contract: sync ScrollArea's scroll position into
    /// HTS so `core.cms.hts().scroll_offset()` reflects the live viewport
    /// state during hit-test and visible-row enumeration.
    ///
    /// Dispatched by `app.rs` pre_layout_sync_scroll_to_lists /
    /// post_layout_sync_scroll_to_lists. The ScrollArea ancestor is
    /// detected as a scroll anchor automatically (widget_tree.rs
    /// scroll_anchor registration); PropertyEditorBody receives
    /// sync_scroll as a ScrollArea descendant. Without this override
    /// the Widget-trait default no-ops, HTS.scroll_y stays at 0, and
    /// `hit_test_row` treats viewport-local Y as content-Y — clicks
    /// after scroll resolve to rows above the actual pointer position.
    ///
    /// Returns true if the offset changed (caller marks layout dirty).
    /// Mirror of `TreeViewBody::sync_scroll` at
    /// `src/widgets/tree_view/body.rs:910-918`.
    fn sync_scroll(&mut self, scroll_y: f32) -> bool {
        let mut core = self.core.borrow_mut();
        let prev = core.cms.hts().scroll_offset();
        if (scroll_y - prev).abs() < 0.01 {
            return false;
        }
        core.cms.hts_mut().scroll_to(scroll_y);
        true
    }

    /// SPEC-HAL-038 Stage 7: pointer left this widget's bounds (moved to
    /// a different widget or out of the window). Clears both the
    /// per-cell hover signal (`hovered_cell`, Data-row cells) and the
    /// whole-row band hover signal (`hovered_row`, Section / SubSection
    /// rows) so all hover-state paint stops. NOT called when the pointer
    /// leaves via PointerDown on this widget (capture takes over) —
    /// that case is handled in B7b.
    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        let mut core = self.core.borrow_mut();
        if core.hovered_cell.is_some() || core.hovered_row.is_some() {
            core.hovered_cell = None;
            core.hovered_row = None;
            drop(core);
            cx.invalidate_layout();
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn needs_viewport_constraint(&self) -> bool {
        // Body is a content widget inside ScrollArea; needs the viewport
        // height to drive HTS visible-row enumeration in B2.
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "PropertyEditorBody"
    }

    fn clip_bounds(&self) -> Option<RectF> {
        // SPEC-HAL-260A: Body has three categories of children —
        // disclosure toggles (tree column), always-mounted Bool
        // Checkboxes (§6.1, Data columns), and inline editors (§6.3,
        // Data columns). A widget-wide clip cannot serve all three.
        //
        // Disclosure-toggle horizontal containment is provided by the
        // eligibility filter at the disclosure-reconciliation site
        // (layout step 4): a toggle is filtered out before mount
        // whenever `bx + TREE_CONTROL_WIDTH > effective_right`. That
        // filter is the primary defense; the previous body-wide
        // `tree_col_clip` was a redundant secondary defense whose
        // destructive side effect was to suppress the §6.1 / §6.3
        // children that live outside the tree column.
        //
        // `self.tree_col_clip` is still populated in layout step 7 in
        // case a future per-child clip site needs it; intentionally
        // not returned here.
        None
    }
}

impl WidgetDowncast for PropertyEditorBody {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
