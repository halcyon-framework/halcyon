// PropertyEditor retained row content under SPEC-HAL-260A.
// Body lays out the current row window, reconciles disclosure/editor children,
// paints realized values and handles pointer selection, including its existing
// captured range extension. The facade retains header/keyboard/resize roles;
// the framework retains actual focus, Capture and tree-lifecycle ownership.

use std::{
    any::Any,
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    core::{
        event::{Event, EventPhase, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        ordered_selection::{OrderedIndex, OrderedSelectionAction},
        scene::{LAYER_CONTENT, LAYER_FOCUS},
        text_engine::compute_control_text_baseline_y,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetKey},
    },
    engines::{cell_source::PropertyValue, hierarchical::VisibleRow},
    utils::id::WidgetInternalId,
    widgets::{
        disclosure_toggle::DisclosureToggle,
        tabular_view::{column::ColumnId, header::shape_stock_data_caption},
    },
};

use super::core::{ColumnIntent, EditIntent, PEIntent, PropertyEditorCore, TreeIntent};
use crate::engines::{cell_mechanics::EditOutcome, cell_source::Cell};

use super::types::{ColumnKind, PropertyNodeKind};
use crate::engines::cell_source::EditExitReason;

// Existing tree indentation per depth level in local layout coordinates.
pub(super) const TREE_INDENT_STEP: f32 = 20.0;

// Horizontal space reserved for the disclosure child inside a tree cell.
const TREE_CONTROL_WIDTH: f32 = 16.0;

/// Retained row-content widget inside a PropertyEditor ScrollArea.
///
/// Shares the facade's core, lays out the current row window, reconciles editor
/// children, paints realized values and handles body pointer selection. The
/// existing range-extension path requests Primary pointer capture; the framework
/// owns granting and routing it. The facade retains keyboard navigation,
/// column resize and the focus scope.
pub struct PropertyEditorBody {
    id:   WidgetInternalId,
    core: Rc<RefCell<PropertyEditorCore>>,

    // Last Layout window used by hit testing, row geometry and child reconciliation.
    visible_rows:    Vec<VisibleRow>,
    first_sorted:    usize,
    viewport_height: f32,
    content_height:  f32,

    // Retained tree-slot geometry; clip_bounds does not publish this as a body clip.
    tree_col_clip: Option<RectF>,

    // Visible, eligible disclosure children keyed by stable node identity.
    disclosure_toggles: HashMap<u64, NodeId>,
}

impl PropertyEditorBody {
    // Start with an empty Layout window and disclosure pool, retaining the supplied shared core.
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
        }
    }

    /// Hit-test: viewport-local Y → visible-row index.
    ///
    /// Delegates to `CellMechanicsSubstrate::hit_test_row`, supplying the
    /// body's layout-cached window (`viewport_height`, `first_sorted`,
    /// `visible_rows.len()`). CMS reads `row_height` / `scroll_offset` from
    /// its owned HTS.
    fn hit_test_row(&self, local_y: f32) -> Option<usize> {
        let core = self.core.borrow();
        core.cms.hit_test_row(local_y, self.viewport_height, self.first_sorted, self.visible_rows.len())
    }

    /// Hit-test: viewport-local (X, Y) → (node_id, column_id).
    ///
    /// Delegates to `CellMechanicsSubstrate::hit_test_cell`, supplying the
    /// body's layout-cached window and the horizontal scroll offset.
    /// Returns `None` over band rows and outside every column slot.
    fn hit_test_cell(&self, local_x: f32, local_y: f32) -> Option<(u64, ColumnId)> {
        let core = self.core.borrow();
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());
        core.cms
            .hit_test_cell(local_x, local_y, self.viewport_height, self.first_sorted, &self.visible_rows, scroll_x)
    }

    /// Check whether viewport-local X falls on a column separator.
    ///
    /// Delegates to `CellMechanicsSubstrate::is_on_separator` with the
    /// horizontal scroll offset. PointerDown on a separator bubbles to
    /// outer/header for resize-arming (INV-RESIZE-ARM-FORWARDING).
    fn is_on_separator(&self, local_x: f32) -> bool {
        let core = self.core.borrow();
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());
        core.cms.is_on_separator(local_x, scroll_x)
    }
}

impl Widget for PropertyEditorBody {
    /// Drains queued editor outcomes, updates the row window and realizes current cells.
    ///
    /// Uses column geometry already prepared by the facade, then reconciles disclosure
    /// and CMS-owned editor children. The returned size uses the supplied allocation;
    /// content size reports current column width and row extent. Commit outcomes use
    /// the existing dispatcher without an automatic topology rebuild.
    ///
    /// # Panics
    ///
    /// Panics if Layout has no current body node. Resolved column geometry is also a
    /// precondition supplied by the owning facade.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let available_width = constraints.max_width;
        let available_height = constraints.max_height;

        // Apply queued editor outcomes before realization and child reconciliation.
        // CommitAndAdvance is mapped to request data but remains a dispatch no-op.
        {
            let mut core = self.core.borrow_mut();
            let outcomes = core.cms.drain_edit_outcomes();
            for outcome in outcomes {
                if let Some(intent) = pe_intent_from_edit_outcome(outcome) {
                    core.dispatch_intent(intent);
                }
            }
        }

        // The facade prepares column geometry first. Gather the current HTS window
        // under one borrow, then derive the local Layout cache after releasing it.
        let core = self.core.borrow_mut();
        core.cms.hts_mut().set_viewport_height(available_height);
        // SPEC-PM-017: engine_first published but not yet consumed here —
        // PE adopts single-source first_sorted at its ladder rung.
        let (visible, total_count, _engine_first) = core.cms.hts_mut().visible_rows_with_total();
        let row_height = core.cms.hts().row_height();
        let indent_step = core.indent_step;
        // SPEC-PM-017: f32 shim — PE rung.
        let scroll_offset = core.cms.hts().scroll_offset() as f32;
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

        // Publish this Layout's row window and derived content extent.
        self.visible_rows = visible;
        self.viewport_height = available_height;
        let content_height = total_count as f32 * row_height;
        self.content_height = content_height;
        self.first_sorted = if row_height > 0.0 { (scroll_offset / row_height).floor() as usize } else { 0 };

        // Realize visible cell values for subsequent cached Paint reads.
        self.core.borrow_mut().cms.realize_cell_values(&self.visible_rows);

        // Reconcile visible disclosure children. Their callbacks resolve the current
        // index from a captured stable ID and use the existing permission gate.
        let self_node_id = cx.current_node().expect("PropertyEditorBody must have current_node during layout");
        self.core.borrow_mut().body_widget_id = cx.tree.widget_id_for_node(self_node_id);

        if let Some((tree_slot_x, tree_slot_width)) = tree_slot_geom {
            // A disclosure child must fit inside the current tree-slot edge.
            let effective_right = tree_slot_x + tree_slot_width - 1.0;

            let eligible_ids: HashSet<u64> = self
                .visible_rows
                .iter()
                .filter(|vr| vr.has_children)
                .filter(|vr| {
                    let indent = vr.depth as f32 * indent_step;
                    let bx = tree_slot_x + indent + (indent_step - TREE_CONTROL_WIDTH) * 0.5;
                    bx + TREE_CONTROL_WIDTH <= effective_right
                })
                .map(|vr| vr.node_id)
                .collect();

            // Retire pool entries that no longer belong to the eligible visible set.
            let stale: Vec<u64> = self.disclosure_toggles.keys().filter(|id| !eligible_ids.contains(id)).copied().collect();
            for id in stale {
                if let Some(child_node) = self.disclosure_toggles.remove(&id) {
                    cx.tree.remove_node(child_node);
                }
            }

            let disclosure_constraints = Constraints::tight(Size::new(TREE_CONTROL_WIDTH, row_height));

            for (i, vr) in self.visible_rows.iter().enumerate() {
                if !eligible_ids.contains(&vr.node_id) {
                    continue;
                }

                let node_id = vr.node_id;

                let child_node = if let Some(&existing) = self.disclosure_toggles.get(&node_id) {
                    // Existing children mirror the latest projected expansion state.
                    if let Some(n) = cx.tree.node_mut(existing) {
                        if let Some(dt) = n.widget.as_any_mut().downcast_mut::<DisclosureToggle>() {
                            dt.set_expanded(vr.expanded);
                        }
                    }
                    existing
                } else {
                    // Resolve the stable target at callback time, after any projection shifts.
                    let core_rc = self.core.clone();
                    let dt = DisclosureToggle::new(vr.expanded).on_toggle(move || {
                        let row_index_opt = core_rc.borrow().cms.hts().index_of(node_id);
                        if let Some(row_index) = row_index_opt {
                            core_rc.borrow_mut().dispatch_intent(PEIntent::Tree(TreeIntent::ToggleExpand { row_index }));
                        }
                    });
                    // Disclosure keys retain the even low-bit tag, distinct from CMS editor keys.
                    let key = Some(WidgetKey::U64(node_id << 1));
                    let child = cx.tree.add_child(self_node_id, Box::new(dt), key, 0);
                    self.disclosure_toggles.insert(node_id, child);
                    child
                };

                cx.layout_child(child_node, disclosure_constraints);

                // Children use content-local row coordinates; the ScrollNode supplies scrolling.
                let indent = vr.depth as f32 * indent_step;
                let bx = tree_slot_x + indent + (indent_step - TREE_CONTROL_WIDTH) * 0.5;
                let by = (self.first_sorted + i) as f32 * row_height;
                cx.set_child_rect(child_node, RectF::new(bx, by, TREE_CONTROL_WIDTH, row_height));
            }
        } else {
            // No current tree slot: retire the retained disclosure children.
            for (_, child_node) in self.disclosure_toggles.drain() {
                cx.tree.remove_node(child_node);
            }
        }

        // CMS owns always-mounted Bool editors; the supplied callback emits an existing Commit.
        if self.visible_rows.is_empty() && total_count == 0 {
            self.core.borrow_mut().cms.retire_always_mounted_editors(cx.tree);
        } else {
            let core_rc = self.core.clone();
            self.core
                .borrow_mut()
                .cms
                .reconcile_always_mounted_editors(cx, self_node_id, &self.visible_rows, move |node_id, col_id, new_val| {
                    let intent = PEIntent::Edit(EditIntent::Commit {
                        row_id:    node_id,
                        column_id: col_id,
                        new_value: PropertyValue::Bool(new_val),
                    });
                    core_rc.borrow_mut().dispatch_intent(intent);
                });
        }

        // CMS reconciles the on-demand editor; recorded exits drain on a following Layout.
        self.core.borrow_mut().cms.reconcile_edit_session_owned(cx, self_node_id, &self.visible_rows);

        // Retain full-content tree-slot geometry. clip_bounds intentionally returns None.
        self.tree_col_clip = tree_slot_geom.map(|(x, w)| RectF::new(x, 0.0, w, content_height));

        // Report the supplied allocation separately from the total scrollable content extent.
        let size = Size::new(available_width, available_height);
        let content_size = Size::new(content_width, content_height);
        LayoutResult::new(size, content_size)
    }

    /// Paints the cached visible window, row feedback, realized cell content and separators.
    ///
    /// Band captions and cells use local clips; this widget does not install a
    /// widget-wide child clip. Mounted editor/disclosure children paint through
    /// ordinary traversal. The per-cell pass retains an immutable core borrow while
    /// reading CMS realization and existing editor-edge state.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let theme = cx.theme;
        let font_size = theme.typography.font_size;
        let sf = cx.scale_factor;
        let bands = theme.data_view_band_recipe();

        // Paint neutral space across the larger content/allocation width, even for an empty window.
        let content_width = self.core.borrow().cms.hts().column_layout().total_width();
        let row_bg_width = content_width.max(rect.width);

        // Keep the existing band-recipe layer offset below row feedback.
        cx.scene.push_rect(
            RectF::new(rect.x, rect.y, row_bg_width, self.content_height.max(rect.height)),
            theme.colors.list.row_background,
            LAYER_CONTENT - 1 - u32::from(bands.is_some()),
            None,
        );

        if self.visible_rows.is_empty() {
            return;
        }

        // Snapshot row kind, selection and focus feedback before the independent row passes.
        let core = self.core.borrow();
        let row_height = core.cms.hts().row_height();
        let indent_step = core.indent_step;
        let tree_col_id = core.tree_column_id;
        let slots: Vec<_> = core.cms.hts().column_layout().body_slots().collect();
        let focused = core.focused;
        let row_meta: Vec<(PropertyNodeKind, bool, bool)> = self
            .visible_rows
            .iter()
            .map(|vr| {
                // Missing metadata keeps the current Data fallback.
                let kind = core.property_nodes.get(&vr.node_id).map_or(PropertyNodeKind::Data, |n| n.kind);
                let is_selected = core.selection.is_selected(vr.node_id);
                let is_focused = core.selection.is_focused(vr.node_id);
                (kind, is_selected, is_focused)
            })
            .collect();
        // Whole-band hover is separate from the per-cell signal used later.
        let hovered_band_row = core.hovered_row;
        drop(core);

        let base_x = rect.x;
        let snapped_y = snap_to_physical(rect.y, sf);
        let first_sorted = self.first_sorted;
        // All row primitives share the same absolute origin and sorted-row offset.
        let row_y_abs = |vi: usize| -> f32 { snapped_y + (first_sorted + vi) as f32 * row_height };

        let list_colors = &theme.colors.list;
        let band_title_style = theme.data_view_title_style();
        let tree_slot = slots.iter().find(|s| Some(s.column_id) == tree_col_id).copied();

        // Bands paint full-width surfaces, hover/focus overlays and captions.
        // Data rows paint selection followed by row focus; cell content follows separately.
        let hovered_row: Option<u64> = hovered_band_row;
        for (i, vr) in self.visible_rows.iter().enumerate() {
            let (kind, is_selected, is_focused_row) = row_meta[i];
            let row_y = row_y_abs(i);
            let row_rect = RectF::new(base_x, row_y, row_bg_width, row_height);
            let row_id = vr.node_id;

            match kind {
                PropertyNodeKind::Section | PropertyNodeKind::SubSection => {
                    let is_section = kind == PropertyNodeKind::Section;
                    let hover = (hovered_row == Some(row_id)).then_some(list_colors.band_hover_overlay);
                    let focus = (is_focused_row && focused).then_some(list_colors.band_focused_overlay);

                    if let Some(recipe) = &bands {
                        let gradient = if is_section { &recipe.section } else { &recipe.subsection };
                        if hover.is_none() && focus.is_none() {
                            cx.scene.push_gradient_rect(row_rect, 0.0, gradient, LAYER_CONTENT - 1, None);
                        } else {
                            // Composite the existing hover then focus over the opaque stops.
                            let mut gradient = gradient.clone();
                            for overlay in [hover, focus].into_iter().flatten() {
                                for stop in &mut gradient.stops {
                                    stop.color = stop.color.lerp(overlay.with_alpha(1.0), overlay.a);
                                }
                            }
                            cx.scene.push_gradient_rect(row_rect, 0.0, &gradient, LAYER_CONTENT - 1, None);
                        }
                        if theme.is_dark() {
                            crate::widgets::section_surfaces::paint_header_rim(cx, row_rect, recipe.header_highlight, LAYER_CONTENT);
                        }
                    } else {
                        let background = if is_section { list_colors.header_background } else { list_colors.subheader_background };
                        cx.scene.push_rect(row_rect, background, LAYER_CONTENT - 1, None);
                        for overlay in [hover, focus].into_iter().flatten() {
                            cx.scene.push_rect(row_rect, overlay, LAYER_CONTENT - 1, None);
                        }
                    }

                    // The caption belongs to the whole band, including across column separators.
                    if let Some(ts) = tree_slot {
                        let tree_col_x = snap_to_physical(base_x + ts.x, sf);
                        let label_clip_w = (row_bg_width - (tree_col_x - base_x)).max(0.0);
                        let label_rect = RectF::new(tree_col_x, row_y, label_clip_w, row_height);
                        cx.scene.begin_clip(label_rect, None);
                        let indent = vr.depth as f32 * indent_step;
                        let text_x = tree_col_x + indent + TREE_CONTROL_WIDTH + theme.list_geom.padding_x;
                        let max_w = label_clip_w - indent - TREE_CONTROL_WIDTH - theme.list_geom.padding_x;
                        if max_w > 0.0 && !vr.label.is_empty() {
                            let run = shape_stock_data_caption(cx.text_engine, &vr.label, band_title_style.as_ref())
                                .unwrap_or_else(|| theme.ui_body(font_size).shape(cx.text_engine, &vr.label));
                            let metrics = if theme.is_dark() { run.metrics() } else { cx.text_engine.font_metrics(font_size) };
                            let baseline_y =
                                row_y + compute_control_text_baseline_y(row_height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
                            let ascent = if band_title_style.is_some() { run.ascent } else { metrics.ascent };
                            cx.text_engine
                                .draw(&run, text_x, baseline_y - ascent, list_colors.text, LAYER_CONTENT, cx.scene);
                        }
                        cx.scene.end_clip();
                    }
                }
                PropertyNodeKind::Data => {
                    if is_selected {
                        let sel_color = if focused { list_colors.row_selected } else { list_colors.row_selected_inactive };
                        cx.scene.push_rect(row_rect, sel_color, LAYER_CONTENT - 1, None);
                    }

                    // The focused row overlay follows selection, gated by facade focus.
                    if is_focused_row && focused {
                        cx.scene.push_rect(row_rect, list_colors.row_focused_overlay, LAYER_CONTENT - 1, None);
                    }
                    if is_selected && theme.desktop_row_selection() {
                        let mark = RectF::new(row_rect.x, row_rect.y, row_rect.width.min(3.0), row_rect.height);
                        cx.scene.push_rect(mark, list_colors.selection_indicator, LAYER_CONTENT, None);
                    }
                }
            }
        }

        // Keep one immutable core borrow across realized-cell reads. Editor children
        // retain their own content/focus drawing while this pass supplies row/cell cues.
        let core = self.core.borrow();
        let column_kinds: HashMap<ColumnId, ColumnKind> = core.column_kinds.clone();
        let focused_column = core.cms.focus().col_id();
        let focus_key = core.selection.focused_key();
        let edit_session_cell = core.cms.edit_session().map(|es| (es.row_id, es.column_id));
        let cms_current_edit_cell = core.cms.current_edit_cell();
        let hovered_cell = core.hovered_cell;
        let hovered_sep = core.hovered_separator;
        let mut integrated_edges = Vec::new();
        let active_sep = core.active_resize_separator;
        // SPEC-PM-017: f32 shim — PE rung.
        let scroll_y = core.cms.hts().scroll_offset() as f32;
        let sep_slots: Vec<_> = core.cms.hts().column_layout().header_slots().collect();

        // Tree captions retain the list inset; value editors use their existing CMS inset.
        let tree_text_padding = theme.list_geom.padding_x;

        // Only Data rows enter this per-cell loop; bands were fully painted above.
        // Registered column kind chooses content without changing slot traversal.
        // SPEC-HAL-260A INV-CELL-PAINT-UNIFORM keeps one Data-row loop with content dispatch by column kind.
        for (i, vr) in self.visible_rows.iter().enumerate() {
            let (kind, is_selected, _is_focused) = row_meta[i];
            // Skip the band rows whose content was already emitted.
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

                // Hover applies uniformly to every current Data-row cell slot.
                if hovered_cell == Some((row_id, slot.column_id)) {
                    cx.scene.push_rect(cell_rect, list_colors.row_hover, LAYER_CONTENT, None);
                }

                // The logical session and still-mounted editor both suppress inline ink
                // until reconciliation retires the child. Bool children own their own ink.
                // Cell values come from the Layout-populated CMS realization cache.
                let cell_opt: Option<&Cell> = core.cms.realized_cell_value(row_id, slot.column_id);
                let is_edit_cell = edit_session_cell == Some((row_id, slot.column_id)) || cms_current_edit_cell == Some((row_id, slot.column_id));
                let is_bool_cell = matches!(cell_opt.map(|c| &c.value), Some(PropertyValue::Bool(_)));

                // Dispatch inline content by the registered column role.
                match column_kinds.get(&slot.column_id).copied() {
                    Some(ColumnKind::NonData) if Some(slot.column_id) == tree_col_id => {
                        // Reserve disclosure space, then draw the label inside its slot clip.
                        cx.scene.begin_clip(cell_rect, None);
                        let text_color = if is_selected { list_colors.text_selected } else { list_colors.text };
                        let indent = vr.depth as f32 * indent_step;
                        let text_x = cell_x + indent + TREE_CONTROL_WIDTH + tree_text_padding;
                        let max_w = cell_clip_w - indent - TREE_CONTROL_WIDTH - tree_text_padding;
                        if max_w > 0.0 && !vr.label.is_empty() {
                            let run = theme.ui_body(font_size).shape(cx.text_engine, &vr.label);
                            let metrics = if theme.is_dark() { run.metrics() } else { cx.text_engine.font_metrics(font_size) };
                            let baseline_y =
                                row_y + compute_control_text_baseline_y(row_height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
                            let text_y = baseline_y - metrics.ascent;
                            cx.text_engine.draw(&run, text_x, text_y, text_color, LAYER_CONTENT, cx.scene);
                        }
                        cx.scene.end_clip();
                    }
                    Some(ColumnKind::Data) => {
                        // CMS paints inline values only when no editor/Bool child owns the cell.
                        if !is_edit_cell && !is_bool_cell {
                            if let Some(cell) = cell_opt {
                                core.cms.paint_one_cell(cx, cell, cell_rect, is_selected);
                            }
                        }
                    }
                    Some(ColumnKind::NonData) | None => {
                        // Other structural roles and unregistered columns emit no inline value.
                    }
                }

                // Integrated child edges are collected for the final joint edge pass.
                // Otherwise, the focused cell gets its existing border only when no editor owns it.
                // SPEC-HAL-260A INV-PE-CELL-FOCUS-ONLY keeps the cursor border at the focused cell, subject to editor edge ownership.
                let integrated = cx.has_cell_editor_edge(row_id, slot.column_id);
                if integrated {
                    let right = snap_to_physical(base_x + slot.x + slot.width, sf);
                    integrated_edges.push((
                        row_id,
                        slot.column_id,
                        RectF::new(cell_x, row_y, right - cell_x, row_height),
                        is_selected,
                        hovered_cell == Some((row_id, slot.column_id)),
                    ));
                }

                if !integrated && Some(slot.column_id) == focused_column && Some(row_id) == focus_key && !is_edit_cell && !is_bool_cell {
                    cx.scene.push_border_rect(cell_rect, theme.colors.borders.focus, 1.0, LAYER_FOCUS, None);
                }
            }
        }

        // Prepare separators after row/cell content.
        let mut separators = Vec::new();

        // Build subtle and active/hover separator runs above existing backgrounds.
        // Separator Y spans the viewport; subtract visible band rows before emitting columns.
        {
            let inter_column_slots = &sep_slots[..sep_slots.len().saturating_sub(1)];

            // Derive ordered band gaps locally; the facade hit test independently reads HTS metadata.
            let sep_y_start = rect.y + scroll_y;
            let sep_y_end = sep_y_start + rect.height;

            let section_bands: Vec<(f32, f32)> = self
                .visible_rows
                .iter()
                .enumerate()
                .filter(|(i, _)| matches!(row_meta[*i].0, PropertyNodeKind::Section | PropertyNodeKind::SubSection))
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
                        continue; // This band ends before the remaining segment cursor.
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
                    separators.push((
                        snap_to_physical(base_x + slot.x + slot.width, sf),
                        RectF::new(sep_x, *seg_y, 1.0, seg_end - seg_y),
                        theme.colors.borders.subtle,
                        LAYER_CONTENT + 1,
                        false,
                        false,
                    ));
                }
            }

            for slot in inter_column_slots {
                let is_active = active_sep == Some(slot.column_id);
                let is_hovered = hovered_sep == Some(slot.column_id);
                if !is_active && !is_hovered {
                    continue;
                }

                let sep_x = snap_to_physical(base_x + slot.x + slot.width - 1.0, sf);
                let (sep_w, sep_color) = if is_active { (2.0, theme.colors.borders.focus) } else { (2.0, theme.colors.borders.default) };
                for (seg_y, seg_end) in &sep_segments {
                    separators.push((
                        snap_to_physical(base_x + slot.x + slot.width, sf),
                        RectF::new(sep_x, *seg_y, sep_w, seg_end - seg_y),
                        sep_color,
                        LAYER_CONTENT + 2,
                        is_active,
                        is_hovered,
                    ));
                }
            }
        }

        cx.paint_property_editor_cell_edges(integrated_edges.iter().copied(), &separators);
    }

    /// Handles the existing body pointer-selection and activation paths.
    ///
    /// The outer filter accepts Target, or Capture while a selection drag is active,
    /// before matching event kind; DoubleClick additionally requires Target. Cross-cell
    /// input requests cancellation independently of the stored policy, and ordinary
    /// pointer movement updates hover without consulting its preference.
    ///
    /// A handled result means routing consumption, not permission approval or a
    /// successful domain write. Capture and focus remain framework-owned.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // This prefilter applies before event-kind dispatch, not only to drag Move/Up.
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

                    // Resolve one cell hit before borrowing mutable core state.
                    let cell_hit = self.hit_test_cell(local_x, local_y);

                    // Snapshot the session before any same-cell refusal or cross-cell Cancel.
                    let edit_session_snapshot = self.core.borrow().cms.edit_session().map(|s| (s.row_id, s.column_id));
                    if let Some((sess_row, sess_col)) = edit_session_snapshot {
                        let same_cell = cell_hit.map(|(r, c)| r == sess_row && c == sess_col).unwrap_or(false);
                        // SPEC-HAL-331 INV-331-7 (draft) describes yielding a press on the active editor's cell.
                        if same_cell {
                            // Leave the active editor's own-cell input unconsumed by Body.
                            return false;
                        }

                        // Cross-cell input requests Cancel regardless of the stored disposition.
                        // The existing permission gate may still refuse the request.
                        self.core.borrow_mut().dispatch_intent(PEIntent::Edit(EditIntent::Cancel {
                            row_id:    sess_row,
                            column_id: sess_col,
                        }));
                    }

                    if pe.modifiers.shift {
                        // Apply the range on press, then retain the same anchor for captured extension.
                        let mut core = self.core.borrow_mut();
                        core.selection_drag_anchor = Some(node_id);
                        core.selection_drag_active = true;
                        core.selection_drag_last = Some(node_id);
                        core.dispatch_intent(PEIntent::Selection(OrderedSelectionAction::ExtendTo { key: node_id }));
                        drop(core);
                        cx.capture_pointer(PointerButton::Primary);
                        cx.invalidate_layout();
                    } else {
                        // Plain/Ctrl/Meta selection retires prior drag state before gated dispatch.
                        let action = if pe.modifiers.ctrl || pe.modifiers.meta {
                            OrderedSelectionAction::Toggle { key: node_id }
                        } else {
                            OrderedSelectionAction::Select { key: node_id }
                        };

                        // Reuse the precomputed column hit before taking a mutable core borrow.
                        let cell_col = cell_hit.map(|(_, c)| c);

                        let mut core = self.core.borrow_mut();
                        core.selection_drag_anchor = None;
                        core.selection_drag_active = false;
                        core.selection_drag_last = None;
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
                    // Captured range extension takes precedence over ordinary hover.
                    let (move_drag_active, anchor_opt) = {
                        let core = self.core.borrow();
                        (core.selection_drag_active, core.selection_drag_anchor)
                    };

                    if move_drag_active {
                        if anchor_opt.is_none() {
                            return false;
                        }

                        let Some(rect) = cx.widget_global_rect() else {
                            return false;
                        };

                        let local_y = pe.global_pos.1 - rect.y;
                        if let Some(vi) = self.hit_test_row(local_y) {
                            let current_id = self.visible_rows[vi].node_id;
                            // Re-dispatch the replacing range only when the reached row changes.
                            if self.core.borrow().selection_drag_last != Some(current_id) {
                                let mut core = self.core.borrow_mut();
                                core.selection_drag_last = Some(current_id);
                                core.dispatch_intent(PEIntent::Selection(OrderedSelectionAction::ExtendTo { key: current_id }));
                                drop(core);
                                cx.invalidate_layout();
                            }
                        }

                        true
                    } else {
                        // Hover is unconditional: resolve either a Data cell or a whole band,
                        // clearing the other signal in the same update.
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
                                if is_band { (None, Some(node_id)) } else { (None, None) }
                            } else {
                                (None, None)
                            }
                        };

                        let mut core = self.core.borrow_mut();
                        if core.hovered_cell != new_hovered_cell || core.hovered_row != new_hovered_row {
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

                    // Range gesture: selection was committed on press and
                    // during any drag-move. Just clear drag state.
                    let mut core = self.core.borrow_mut();
                    core.selection_drag_anchor = None;
                    core.selection_drag_active = false;
                    core.selection_drag_last = None;
                    drop(core);

                    cx.release_pointer();
                    cx.invalidate_layout();
                    true
                }
                PointerEventKind::DoubleClick => {
                    // Target Primary DoubleClick toggles eligible structural rows or starts
                    // an eligible Data editor. Keep the existing separator and session guards.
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

                    // Bands activate as whole rows; Data rows continue to cell resolution.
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
                            self.core.borrow_mut().dispatch_intent(PEIntent::Tree(TreeIntent::ToggleExpand { row_index }));
                        }
                        cx.invalidate_layout();
                        return true;
                    }

                    // Resolve the Data row's tree-versus-value column before activation.
                    let (node_id, col_id) = match self.hit_test_cell(local_x, local_y) {
                        Some(pair) => pair,
                        None => return false,
                    };

                    // Matching editor cells retain their gesture. Other cells request Cancel
                    // before the existing activation branch; a permission gate can refuse it.
                    let edit_session_snapshot = self.core.borrow().cms.edit_session().map(|s| (s.row_id, s.column_id));
                    if let Some((sess_row, sess_col)) = edit_session_snapshot {
                        if sess_row == node_id && sess_col == col_id {
                            return false;
                        }

                        self.core.borrow_mut().dispatch_intent(PEIntent::Edit(EditIntent::Cancel {
                            row_id:    sess_row,
                            column_id: sess_col,
                        }));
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
                            // Resolve a current row index before gated topology dispatch.
                            let row_index_opt = self.core.borrow().cms.hts().index_of(node_id);
                            if let Some(row_index) = row_index_opt {
                                self.core.borrow_mut().dispatch_intent(PEIntent::Tree(TreeIntent::ToggleExpand { row_index }));
                            }
                            cx.invalidate_layout();
                            true
                        }
                        Some(ColumnKind::Data) => {
                            // Only editable, non-Bool/non-ReadOnly cells request on-demand edit entry.
                            let editable_non_bool = {
                                let core = self.core.borrow();
                                let ds = core.data_source.clone();
                                drop(core);
                                ds.as_ref()
                                    .and_then(|ds| {
                                        ds.borrow()
                                            .cell(node_id, col_id)
                                            .map(|c| c.editable && !matches!(c.value, PropertyValue::Bool(_) | PropertyValue::ReadOnly(_)))
                                    })
                                    .unwrap_or(false)
                            };

                            if !editable_non_bool {
                                return false;
                            }

                            self.core.borrow_mut().dispatch_intent(PEIntent::Edit(EditIntent::Begin {
                                row_id:    node_id,
                                column_id: col_id,
                            }));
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

    /// Forwards the supplied `f32` scroll offset to HTS as `f64`, without a local clamp.
    ///
    /// Returns `false` when the difference from the current offset is below `0.01`.
    /// Otherwise forwards the value and returns `true` for the framework's existing
    /// Layout invalidation path.
    fn sync_scroll(&mut self, scroll_y: f32) -> bool {
        let core = self.core.borrow_mut();
        let prev = core.cms.hts().scroll_offset();
        // SPEC-PM-017: the f32 inbound offset is a rung-3 limitation
        // (ScrollArea core is still f32); widen at the boundary.
        if (scroll_y as f64 - prev).abs() < 0.01 {
            return false;
        }

        core.cms.hts_mut().scroll_to(scroll_y as f64);
        true
    }

    /// Clears either stored hover signal and requests Layout only when a signal was present.
    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        let mut core = self.core.borrow_mut();
        if core.hovered_cell.is_some() || core.hovered_row.is_some() {
            core.hovered_cell = None;
            core.hovered_row = None;
            drop(core);
            cx.invalidate_layout();
        }
    }

    /// Returns the body's stable retained widget identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Requests a viewport constraint for current HTS visible-row enumeration.
    fn needs_viewport_constraint(&self) -> bool {
        true
    }

    /// Returns the diagnostic type name `PropertyEditorBody`.
    fn debug_type_name(&self) -> &'static str {
        "PropertyEditorBody"
    }

    /// Returns `None`; no widget-wide child clip is installed here.
    ///
    /// Disclosure containment uses the Layout eligibility check. The retained
    /// `tree_col_clip` geometry is not returned as a clip for all editor children.
    fn clip_bounds(&self) -> Option<RectF> {
        None
    }
}

impl WidgetDowncast for PropertyEditorBody {
    /// Exposes this body for immutable concrete-type downcasting.
    fn as_any(&self) -> &dyn Any {
        self
    }

    /// Exposes this body for mutable concrete-type downcasting.
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

// Map stored CMS outcomes into the existing PE request vocabulary.
// Commit and CommitAndAdvance need a value; Cancel/ForcedCancel discard it.
// This conversion does not implement the core's empty advancement branch.
fn pe_intent_from_edit_outcome(outcome: EditOutcome) -> Option<PEIntent> {
    let EditOutcome { row, col, reason, value } = outcome;
    match (reason, value) {
        (EditExitReason::Commit, Some(v)) => Some(PEIntent::Edit(EditIntent::Commit {
            row_id:    row,
            column_id: col,
            new_value: v,
        })),
        (EditExitReason::Cancel | EditExitReason::ForcedCancel, _) => Some(PEIntent::Edit(EditIntent::Cancel {
            row_id:    row,
            column_id: col,
        })),
        (EditExitReason::CommitAndAdvance { direction }, Some(v)) => Some(PEIntent::Edit(EditIntent::CommitAndAdvance {
            row_id: row,
            column_id: col,
            new_value: v,
            direction,
        })),
        _ => None,
    }
}

#[cfg(test)]
mod text_z_order_tests {
    use super::*;
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            icon::IconRegistry,
            paint::Color,
            scene::{GradientRectNode, SceneNode, TextNode},
            theme::Theme,
            widget_tree::WidgetTree,
        },
        engines::cell_source::{CellSource, PropertyValue},
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::{
            property_editor::{PropertyDataSource, PropertyEditor, PropertyNode},
            scroll_area::ScrollArea,
        },
    };

    struct SectionSource;

    impl CellSource for SectionSource {
        fn cell(&self, _row_id: u64, _column_id: ColumnId) -> Option<Cell> {
            None
        }

        fn commit_cell(&mut self, _row_id: u64, _column_id: ColumnId, _new_value: PropertyValue) -> bool {
            false
        }

        fn revision(&self) -> u64 {
            0
        }
    }

    impl PropertyDataSource for SectionSource {
        fn nodes(&self) -> Vec<PropertyNode> {
            vec![
                PropertyNode {
                    node_id:   1,
                    label:     "Section".into(),
                    parent_id: None,
                    kind:      PropertyNodeKind::Section,
                },
                PropertyNode {
                    node_id:   2,
                    label:     "SubSection".into(),
                    parent_id: Some(1),
                    kind:      PropertyNodeKind::SubSection,
                },
            ]
        }
    }

    fn collect<'a>(nodes: &'a [SceneNode], texts: &mut Vec<&'a TextNode>, bands: &mut Vec<&'a GradientRectNode>) {
        for node in nodes {
            match node {
                SceneNode::Text(text) => texts.push(text),
                SceneNode::GradientRect(band) => bands.push(band),
                SceneNode::RetainedFragment(fragment) => collect(&fragment.children, texts, bands),
                SceneNode::Clip(clip) => collect(&clip.children, texts, bands),
                SceneNode::Layer(layer) => collect(&layer.children, texts, bands),
                SceneNode::Scroll(scroll) => collect(&scroll.children, texts, bands),
                _ => {}
            }
        }
    }

    #[test]
    fn explicit_text_z_property_section_label_is_above_band_fill() {
        let mut editor = PropertyEditor::new();
        editor.add_name_column("Property");
        editor.set_data_source(Rc::new(RefCell::new(SectionSource)));
        editor.hts_handle().borrow_mut().expand_by_id(1);
        let body = editor.create_body_widget();

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(editor), None, 0);
        let scroll_area = tree.add_child(root, Box::new(ScrollArea::new_unwired().with_scrollbars(false)), None, 0);
        let body = tree.add_child(scroll_area, Box::new(body), None, 0);
        tree.node_mut(scroll_area)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body);

        let mut harness = RetainedSceneTestHarness::new();
        let mut text_engine = FontManagerTextEngine::new();
        for (theme, colors) in [
            (Theme::light(), [(0xf5f6f6, 0xe1e3e5), (0xeceeef, 0xdde0e2), (0xf3f4f4, 0xe7e9ea)]),
            (Theme::dark(), [(0x303234, 0x303234), (0x303234, 0x303234), (0x2b2d2f, 0x2b2d2f)]),
        ] {
            tree.mark_subtree_dirty(root);
            let frame = harness.frame(&mut tree, root, Constraints::tight(Size::new(360.0, 160.0)), &theme, &mut text_engine, &IconRegistry::new(&[]));

            let mut texts = Vec::new();
            let mut bands = Vec::new();
            collect(&frame.scene_root, &mut texts, &mut bands);
            for ((caption, layer), (top, bottom)) in [("Property", LAYER_CONTENT), ("Section", LAYER_CONTENT - 1), ("SubSection", LAYER_CONTENT - 1)]
                .into_iter()
                .zip(colors)
            {
                let text = texts.iter().find(|text| text.text == caption).unwrap();
                let binding = text.binding.as_ref().unwrap().face();
                let face = ttf_parser::Face::parse(binding.data(), 0).unwrap();
                assert_eq!(face.weight().to_number(), if theme.is_dark() { 500 } else { 475 });
                assert!(!face.is_variable() && !face.is_italic());
                let band = bands
                    .iter()
                    .find(|band| {
                        band.z_index == layer && band.gradient.stops[0].color == Color::from_hex(top) && band.gradient.stops[1].color == Color::from_hex(bottom)
                    })
                    .unwrap();
                assert_eq!(band.rect.width, 360.0);
                assert_eq!(band.radius, 0.0);
                assert!(band.z_index < text.z_index);
            }
        }
    }
}
