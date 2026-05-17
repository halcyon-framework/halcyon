// =============================================================================
// SPEC-HAL-260: PropertyEditor Widget
// =============================================================================
//
// INV-PE-006: No ListView dependency. Composes HTS + ColumnGeometryEngine.
// Follows TreeView pattern: outer widget + ScrollArea + inner body.
// =============================================================================

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::core::event::{
    CursorIcon, Event, EventPhase, KeyCode, KeyEvent, PointerButton, PointerEventKind,
};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size, snap_to_physical};
use crate::core::ordered_selection::OrderedIndex;
use crate::core::paint::{LAYER_CONTENT, LAYER_OVERLAY, RoundedCorners, TextBackgroundSpan};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::engines::hierarchical::{HierarchicalTabularSubstrate, NodeMeta, VisibleRow};
use crate::model::default_selection_resolver::DefaultSelectionResolver;
use crate::model::selection_resolver::{CommittedValue, OptionId, ResolverHandle};
use crate::runtime::actions::Shortcut;
use crate::utils::id::{TreeWidgetId, WidgetInternalId};
use crate::widgets::combo_box::ComboBox;
use crate::widgets::disclosure_indicator::paint_disclosure_indicator;
use crate::widgets::label::Label;
use crate::widgets::tabular_view::column::{Column, ColumnId, ColumnModel};
use crate::widgets::tabular_view::row::{RowId, RowProjection};
use crate::widgets::tabular_view::tree_paint::{self, TreeChromeConfig, TreeRenderData};
use crate::widgets::text_field::TextField;

use super::types::{PropertyDataSource, PropertyNode, PropertyValue};

// =============================================================================
// Editor widget factory (SPEC-HAL-260 §6.1)
// =============================================================================

fn linear_to_srgb(c: f32) -> u8 {
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Create an editor widget for a PropertyValue.
/// Mounted on double-click, unmounted on commit/cancel.
fn create_edit_widget(value: &PropertyValue) -> Option<Box<dyn Widget>> {
    match value {
        PropertyValue::Bool(checked) => {
            let resolver = ResolverHandle::new(DefaultSelectionResolver::strict());
            let mut cb = ComboBox::new(resolver);
            let opts: Vec<(OptionId, &str)> = vec![
                (OptionId::from_raw(0), "No"),
                (OptionId::from_raw(1), "Yes"),
            ];
            cb.set_options(&opts);
            let idx = if *checked { 1u64 } else { 0u64 };
            cb.set_input_text(if *checked {
                "Yes".to_string()
            } else {
                "No".to_string()
            });
            Some(Box::new(cb))
        }
        PropertyValue::String(s) => Some(Box::new(TextField::new().with_text(s.clone()))),
        PropertyValue::Integer(n) => Some(Box::new(TextField::new().with_text(n.to_string()))),
        PropertyValue::Float(f) => Some(Box::new(TextField::new().with_text(format!("{:.2}", f)))),
        PropertyValue::KeyBinding(_) => None, // Keybind capture mode — no widget
        PropertyValue::Color(c) => {
            let hex = format!(
                "#{:02X}{:02X}{:02X}",
                linear_to_srgb(c.r),
                linear_to_srgb(c.g),
                linear_to_srgb(c.b),
            );
            Some(Box::new(TextField::new().with_text(hex)))
        }
        PropertyValue::Choice { selected, options } => {
            let resolver = ResolverHandle::new(DefaultSelectionResolver::strict());
            let mut cb = ComboBox::new(resolver);
            let opts: Vec<(OptionId, &str)> = options
                .iter()
                .enumerate()
                .map(|(i, s)| (OptionId::from_raw(i as u64), s.as_str()))
                .collect();
            cb.set_options(&opts);
            if *selected < options.len() {
                cb.set_input_text(options[*selected].clone());
            }
            Some(Box::new(cb))
        }
        PropertyValue::ReadOnly(_) | PropertyValue::Section => None,
    }
}

/// Tree indentation per depth level (pixels).
const TREE_INDENT_STEP: f32 = 20.0;

/// Width of the tree control zone (disclosure hit area).
const TREE_CONTROL_WIDTH: f32 = 16.0;

/// Hit-test slop for column separator detection (each side, pixels).
const SEPARATOR_HIT_HALF_WIDTH: f32 = 3.0;

// =============================================================================
// Resize state machine (mirrors TreeView::ResizeState).
// =============================================================================

#[derive(Debug, Clone, Copy, PartialEq)]
enum ResizeState {
    Idle,
    Armed {
        column_id: ColumnId,
        start_x: f32,
        initial_width: f32,
    },
    Dragging {
        column_id: ColumnId,
        start_x: f32,
        initial_width: f32,
    },
}

impl Default for ResizeState {
    fn default() -> Self {
        Self::Idle
    }
}

// =============================================================================
// Shared core (Rc<RefCell> between PropertyEditor and PropertyEditorBody).
// =============================================================================

struct PropertyEditorCore {
    /// Hierarchical engine composition.
    hts: HierarchicalTabularSubstrate,
    /// Property metadata indexed by node_id.
    nodes: HashMap<u64, PropertyNode>,
    /// Column IDs for the two-column layout.
    name_column_id: ColumnId,
    value_column_id: ColumnId,
    /// Column titles.
    column_titles: HashMap<ColumnId, String>,
    /// Whether the parent PropertyEditor currently has keyboard focus.
    focused: bool,
    /// Currently hovered separator (paint-time visual feedback).
    hovered_separator: Option<ColumnId>,
    /// Currently active resize separator.
    active_resize_separator: Option<ColumnId>,
    /// Data revision (tracks when to re-read properties).
    data_revision: u64,
    /// Requested scroll_y for focus reveal.
    requested_scroll_y: Option<f32>,
    /// Cached scale factor for geometry resolution.
    scale_factor: f32,
    /// Currently focused node_id (for keyboard navigation).
    focused_node_id: Option<u64>,
    /// Body widget id for layout invalidation when columns resize.
    body_widget_id: Option<TreeWidgetId>,
    /// Data source for commit callbacks. Stored as Rc<RefCell> so
    /// mounted widget callbacks can call commit().
    data_source: Option<Rc<RefCell<dyn PropertyDataSource>>>,
    /// Called when a property value is committed by the user.
    /// Args: (node_id, new_value).
    on_property_changed: Option<Box<dyn Fn(u64, &PropertyValue)>>,
    /// Tree chrome configuration.
    tree_chrome: TreeChromeConfig,
    /// Mirror of body's editing_node_id, readable from outer PropertyEditor
    /// for keyboard guard checks.
    editing_node_id: Option<u64>,
    /// TreeWidgetId of the mounted editing widget. Used for event forwarding.
    editing_child_widget_id: Option<TreeWidgetId>,
    /// Pending commit set by outer PropertyEditor's keyboard handler.
    /// Consumed by the body's next layout pass.
    pending_commit: Option<u64>,
    /// Pending cancel set by outer PropertyEditor's keyboard handler.
    /// Consumed by the body's next layout pass.
    pending_cancel: Option<u64>,
    /// When true, PropertyEditor captures the next key combination
    /// for a KeyBinding property. No editor widget is mounted.
    keybind_capture: bool,
    /// Active filter query. Case-insensitive substring match on labels.
    /// None = show all. Empty string = show all.
    filter_query: Option<String>,
    /// Revision counter for filter changes. Body checks this
    /// to know when to re-filter visible_rows.
    filter_revision: u64,
    /// All value column IDs (first is primary, same as value_column_id).
    value_column_ids: Vec<ColumnId>,
    /// Column index of the cell being edited (0 for primary value).
    editing_column: usize,
    /// Current validation error message (shown inline).
    validation_error: Option<String>,
    /// Whether the built-in filter bar is enabled.
    filter_enabled: bool,
    /// NodeId of the internally created filter TextField.
    filter_child_node: Option<NodeId>,
    /// TreeWidgetId of the internal filter TextField.
    filter_child_widget_id: Option<TreeWidgetId>,
    /// Height of the filter bar (0.0 if disabled).
    filter_bar_height: f32,
    /// NodeId of the ScrollArea child. Stored to avoid
    /// children ordering ambiguity when filter is added.
    scroll_area_node: Option<NodeId>,
    /// TreeWidgetId of the outer PropertyEditor widget.
    /// Used by body layout to return focus after filter dismiss.
    outer_widget_id: Option<TreeWidgetId>,
    /// When true, body layout clears the filter TextField's text.
    pending_clear_filter_text: bool,
    /// Node being edited. Set on activation, cleared only by
    /// successful commit or cancel. Used by Escape handler.
    /// Decoupled from editing_node_id which is touched by Enter.
    cancel_node_id: Option<u64>,
}

impl PropertyEditorCore {
    /// Apply a committed value: update the local node map, notify the
    /// data source, and notify the consumer callback.
    ///
    /// SPEC-HAL-260 §6.2: Editor commit pipeline.
    fn commit_value(&mut self, node_id: u64, new_value: PropertyValue) {
        let column = self.editing_column;

        // Column 0 owns PropertyNode::value; extra columns are managed by the
        // data source via commit_cell().
        if column == 0 {
            if let Some(node) = self.nodes.get_mut(&node_id) {
                node.value = new_value.clone();
            }
        }

        // Notify data source via commit_cell (defaults to commit() for column 0).
        if let Some(ds) = &self.data_source {
            ds.borrow_mut()
                .commit_cell(node_id, column, new_value.clone());
        }

        // Notify consumer callback.
        if let Some(cb) = &self.on_property_changed {
            cb(node_id, &new_value);
        }
    }
}

// =============================================================================
// PropertyEditor (outer composite widget).
// =============================================================================

/// PropertyEditor — hierarchical, two-column property inspector.
///
/// SPEC-HAL-260: Composes HierarchicalTabularSubstrate + ColumnGeometryEngine.
/// Phase 1: Display only — no editing, no CellHost.
pub struct PropertyEditor {
    id: WidgetInternalId,
    core: Rc<RefCell<PropertyEditorCore>>,
    header_height: f32,
    resize_state: ResizeState,
    /// Cached body widget; created on first access via create_body_widget().
    body_taken: bool,
    last_filter_revision: u64,
}

impl PropertyEditor {
    /// Create a new PropertyEditor with two columns: Name and Value.
    pub fn new() -> Self {
        let mut hts = HierarchicalTabularSubstrate::new();
        hts.set_row_height(24.0);

        // Two columns: Name (preferred 200, min 100) and Value (preferred 200, min 80).
        let name_col = Column::new(200.0).with_min_width(100.0);
        let value_col = Column::new(200.0).with_min_width(80.0).with_flex(1.0);
        let name_column_id = name_col.id;
        let value_column_id = value_col.id;
        let mut model = ColumnModel::new();
        model.push(name_col);
        model.push(value_col);
        hts.set_columns(model);

        let mut titles = HashMap::new();
        titles.insert(name_column_id, "Name".to_string());
        titles.insert(value_column_id, "Value".to_string());

        Self {
            id: WidgetInternalId::new(),
            core: Rc::new(RefCell::new(PropertyEditorCore {
                hts,
                nodes: HashMap::new(),
                name_column_id,
                value_column_id,
                column_titles: titles,
                focused: false,
                hovered_separator: None,
                active_resize_separator: None,
                data_revision: 0,
                requested_scroll_y: None,
                scale_factor: 1.0,
                focused_node_id: None,
                body_widget_id: None,
                data_source: None,
                on_property_changed: None,
                tree_chrome: TreeChromeConfig::property_editor(),
                editing_node_id: None,
                editing_child_widget_id: None,
                pending_commit: None,
                pending_cancel: None,
                keybind_capture: false,
                filter_query: None,
                filter_revision: 0,
                value_column_ids: Vec::new(),
                editing_column: 0,
                validation_error: None,
                filter_enabled: false,
                filter_child_node: None,
                filter_child_widget_id: None,
                filter_bar_height: 0.0,
                scroll_area_node: None,
                outer_widget_id: None,
                pending_clear_filter_text: false,
                cancel_node_id: None,
            })),
            header_height: 24.0,
            resize_state: ResizeState::Idle,
            body_taken: false,
            last_filter_revision: 0,
        }
    }

    /// Enable or disable the built-in filter bar.
    ///
    /// When enabled, PropertyEditor creates an internal filter
    /// TextField above the column headers. Press '/' or 'f' to
    /// focus it. Escape clears and returns focus to the list.
    pub fn enable_filter(&mut self, enabled: bool) {
        self.core.borrow_mut().filter_enabled = enabled;
    }

    /// Create the body content widget. Add as content of a ScrollArea.
    pub fn create_body_widget(&mut self) -> PropertyEditorBody {
        assert!(
            !self.body_taken,
            "create_body_widget() called more than once"
        );
        self.body_taken = true;
        PropertyEditorBody::new(self.core.clone())
    }

    /// Set the data source. Reads properties() and rebuilds the tree.
    ///
    /// SPEC-HAL-260 §6.2: Stored as Rc<RefCell> so mounted editor
    /// widget callbacks can call commit() on it.
    pub fn set_data_source(&mut self, source: Rc<RefCell<dyn PropertyDataSource>>) {
        let (props, revision) = {
            let s = source.borrow();
            (s.properties(), s.revision())
        };

        // Move PropertyNodes into the keyed map.
        let mut node_map: HashMap<u64, PropertyNode> = HashMap::with_capacity(props.len());
        for p in props {
            node_map.insert(p.node_id, p);
        }

        // Read column configuration from data source.
        let value_col_labels = source.borrow().value_columns();

        // Create columns: Name + N value columns.
        let mut model = ColumnModel::new();
        let name_col = Column::new(200.0).with_min_width(100.0);
        let name_column_id = name_col.id;
        model.push(name_col);

        let mut value_column_ids: Vec<ColumnId> = Vec::new();
        for (i, _label) in value_col_labels.iter().enumerate() {
            let col = Column::new(200.0)
                .with_min_width(80.0)
                .with_flex(if i == 0 { 1.0 } else { 1.0 });
            value_column_ids.push(col.id);
            model.push(col);
        }

        let mut core = self.core.borrow_mut();
        core.hts.set_columns(model);
        core.name_column_id = name_column_id;
        core.value_column_id = value_column_ids[0]; // Primary value column
        core.value_column_ids = value_column_ids.clone();

        // Column titles.
        let mut titles = HashMap::new();
        titles.insert(name_column_id, "Name".to_string());
        for (i, label) in value_col_labels.iter().enumerate() {
            titles.insert(core.value_column_ids[i], label.clone());
        }
        core.column_titles = titles;

        core.nodes = node_map;
        core.data_revision = revision;
        core.focused_node_id = None;
        core.data_source = Some(source);
        drop(core);

        // Build HTS tree data from nodes (no filter on initial load).
        self.rebuild_hts_data();
    }

    /// Rebuild HTS tree data from core.nodes, optionally filtered.
    ///
    /// When filter_query is Some, only nodes whose label matches
    /// (plus their parent sections) are included. When None, all
    /// nodes are included.
    ///
    /// This is the ONLY place HTS row data is set. Filter changes
    /// call this to rebuild the tree.
    fn rebuild_hts_data(&self) {
        let mut core = self.core.borrow_mut();

        // Collect all nodes in insertion order (by node_id).
        let mut all_nodes: Vec<&PropertyNode> = core.nodes.values().collect();
        all_nodes.sort_by_key(|n| n.node_id);

        // Determine which nodes pass the filter.
        let filter_query = core.filter_query.clone();
        let included_ids: std::collections::HashSet<u64> = if let Some(ref query) = filter_query {
            // First pass: direct label matches.
            let mut matching: std::collections::HashSet<u64> = std::collections::HashSet::new();
            for node in &all_nodes {
                if node.value.is_section() {
                    continue; // Sections are kept only if children match
                }
                if node.label.to_lowercase().contains(query) {
                    matching.insert(node.node_id);
                }
            }

            // Second pass: include parent sections of matching nodes.
            let mut included = matching.clone();
            for node in &all_nodes {
                if matching.contains(&node.node_id) {
                    if let Some(parent_id) = node.parent_id {
                        included.insert(parent_id);
                    }
                }
            }
            included
        } else {
            // No filter — include everything.
            all_nodes.iter().map(|n| n.node_id).collect()
        };

        // Build filtered NodeMeta list.
        let filtered_nodes: Vec<&PropertyNode> = all_nodes
            .iter()
            .filter(|n| included_ids.contains(&n.node_id))
            .copied()
            .collect();

        // Build id_to_phys for the filtered set.
        let mut id_to_phys: HashMap<u64, usize> = HashMap::new();
        for (i, n) in filtered_nodes.iter().enumerate() {
            id_to_phys.insert(n.node_id, i);
        }

        let mut has_child_flags = vec![false; filtered_nodes.len()];
        for n in &filtered_nodes {
            if let Some(parent_id) = n.parent_id {
                if let Some(&parent_idx) = id_to_phys.get(&parent_id) {
                    has_child_flags[parent_idx] = true;
                }
            }
        }

        let mut depths = vec![0u32; filtered_nodes.len()];
        let mut node_metas: Vec<NodeMeta> = Vec::with_capacity(filtered_nodes.len());
        for (i, n) in filtered_nodes.iter().enumerate() {
            let depth = match n.parent_id {
                Some(parent_id) => match id_to_phys.get(&parent_id) {
                    Some(&parent_idx) => depths[parent_idx] + 1,
                    None => 0,
                },
                None => 0,
            };
            depths[i] = depth;

            node_metas.push(NodeMeta {
                node_id: n.node_id,
                parent_index: n.parent_id.and_then(|pid| id_to_phys.get(&pid).copied()),
                depth,
                has_children: has_child_flags[i],
                label: n.label.clone(),
            });
        }

        core.hts.set_tree_data(node_metas);
    }

    /// Set callback for property value changes.
    ///
    /// SPEC-HAL-260 §6.2: Called after the data source has been notified
    /// of a commit. Args: (node_id, new_value).
    pub fn set_on_property_changed<F>(&mut self, callback: F)
    where
        F: Fn(u64, &PropertyValue) + 'static,
    {
        self.core.borrow_mut().on_property_changed = Some(Box::new(callback));
    }

    /// Filter visible properties by label substring (case-insensitive).
    ///
    /// When a filter is active, only properties whose label contains the
    /// query are shown. Section headers remain visible when any child
    /// matches. Empty string or None clears the filter.
    ///
    /// Consumer provides the UI (TextField, search bar, etc.) and
    /// calls this method on change.
    pub fn set_filter(&mut self, query: &str) {
        let q = if query.is_empty() {
            None
        } else {
            Some(query.to_lowercase())
        };
        let mut core = self.core.borrow_mut();
        core.filter_query = q;
        core.filter_revision += 1;
    }

    /// Clear the active filter. Shows all properties.
    pub fn clear_filter(&mut self) {
        let mut core = self.core.borrow_mut();
        core.filter_query = None;
        core.filter_revision += 1;
    }

    /// Force PropertyEditor to re-read from the data source.
    ///
    /// Called by consumers when external data changes that aren't
    /// reflected in revision(). Triggers a full re-read of
    /// properties() on the next layout pass.
    pub fn invalidate_data(&mut self) {
        // Set data_revision to a value that won't match the data source's
        // revision, forcing a re-read on the next layout pass.
        self.core.borrow_mut().data_revision = u64::MAX;
    }

    /// Set tree chrome configuration (guides, disclosure, click behavior).
    pub fn set_tree_chrome(&mut self, config: TreeChromeConfig) {
        self.core.borrow_mut().tree_chrome = config;
    }

    /// Get a handle for external control of this PropertyEditor.
    ///
    /// The handle can be stored by the consumer and used to call
    /// set_filter() / clear_filter() / invalidate_data() from
    /// outside the widget tree (e.g., from Screen::handle_input
    /// or a filter TextField callback).
    pub fn handle(&self) -> PropertyEditorHandle {
        PropertyEditorHandle {
            core: self.core.clone(),
        }
    }

    /// Hit-test header separators (returns column whose right edge is near `local_x`).
    fn hit_test_separator(&self, local_x: f32) -> Option<ColumnId> {
        let core = self.core.borrow();
        let layout = core.hts.try_column_layout()?;
        let slots: Vec<_> = layout.header_slots().collect();
        drop(core);

        if slots.is_empty() {
            return None;
        }

        for slot in &slots[..slots.len().saturating_sub(1)] {
            let sep_x = slot.x + slot.width - 1.0;
            if (local_x - sep_x).abs() <= SEPARATOR_HIT_HALF_WIDTH {
                return Some(slot.column_id);
            }
        }
        None
    }

    /// Get the resolved width for a column.
    fn get_column_width(&self, column_id: ColumnId) -> Option<f32> {
        let core = self.core.borrow();
        core.hts
            .try_column_layout()?
            .header_slots()
            .find(|s| s.column_id == column_id)
            .map(|s| s.width)
    }

    /// Apply column width via HTS.
    fn apply_column_width(&mut self, column_id: ColumnId, width: f32) {
        self.core
            .borrow_mut()
            .hts
            .set_column_width(column_id, width);
    }

    fn finalize_resize(&mut self) {
        self.resize_state = ResizeState::Idle;
        let mut core = self.core.borrow_mut();
        core.active_resize_separator = None;
        core.hovered_separator = None;
    }

    fn cancel_resize(&mut self) {
        if let ResizeState::Dragging {
            column_id,
            initial_width,
            ..
        } = self.resize_state
        {
            self.apply_column_width(column_id, initial_width);
        }
        self.finalize_resize();
    }

    fn handle_keyboard(&mut self, cx: &mut EventContext, event: &KeyEvent) -> bool {
        if !event.is_down {
            return true; // Consume key-up — prevent spatial nav leak
        }

        // Escape cancels active resize.
        if event.key_code == KeyCode::Escape && !matches!(self.resize_state, ResizeState::Idle) {
            if matches!(self.resize_state, ResizeState::Dragging { .. }) {
                cx.release_pointer();
            }
            self.cancel_resize();
            cx.invalidate_layout();
            return true;
        }

        // Resolve current visible rows for navigation context.
        let (visible_rows, focused_id) = {
            let mut core = self.core.borrow_mut();
            let vrs = core.hts.visible_rows();
            (vrs, core.focused_node_id)
        };

        if visible_rows.is_empty() {
            // No rows to navigate. Absorb navigation keys to prevent
            // framework spatial nav from stealing focus (e.g., to filter TextField).
            return matches!(
                event.key_code,
                KeyCode::Up
                    | KeyCode::Down
                    | KeyCode::Left
                    | KeyCode::Right
                    | KeyCode::Tab
                    | KeyCode::Enter
            );
        }

        // Find the index in visible_rows of the currently focused node, or default to 0.
        let current_vi = focused_id
            .and_then(|id| visible_rows.iter().position(|vr| vr.node_id == id))
            .unwrap_or(0);

        match event.key_code {
            KeyCode::Enter => {
                // Activate editing for the focused row.
                return self.activate_editing(cx);
            }
            KeyCode::Up => {
                let new_vi = current_vi.saturating_sub(1);
                let new_id = visible_rows[new_vi].node_id;
                let mut core = self.core.borrow_mut();
                core.focused_node_id = Some(new_id);
                let body_id = core.body_widget_id;
                drop(core);
                self.request_reveal(new_id);
                cx.invalidate_layout();
                if let Some(bid) = body_id {
                    cx.invalidate_layout_by_id(bid);
                }
                true
            }
            KeyCode::Down => {
                let new_vi = (current_vi + 1).min(visible_rows.len() - 1);
                let new_id = visible_rows[new_vi].node_id;
                let mut core = self.core.borrow_mut();
                core.focused_node_id = Some(new_id);
                let body_id = core.body_widget_id;
                drop(core);
                self.request_reveal(new_id);
                cx.invalidate_layout();
                if let Some(bid) = body_id {
                    cx.invalidate_layout_by_id(bid);
                }
                true
            }
            KeyCode::Left => {
                let vr = &visible_rows[current_vi];
                if vr.has_children && vr.expanded {
                    let node_id = vr.node_id;
                    let body_id = {
                        let mut core = self.core.borrow_mut();
                        core.hts.collapse_by_id(node_id);
                        core.body_widget_id
                    };
                    cx.invalidate_layout();
                    if let Some(bid) = body_id {
                        cx.invalidate_layout_by_id(bid);
                    }
                } else {
                    // Move to parent if any.
                    let mut core = self.core.borrow_mut();
                    let phys = core.hts.topology().index_for_id(vr.node_id);
                    let parent_id = phys
                        .and_then(|p| {
                            core.hts
                                .topology()
                                .node_meta(p)
                                .and_then(|m| m.parent_index)
                        })
                        .map(|pi| core.hts.topology().node_id(pi));
                    if let Some(pid) = parent_id {
                        core.focused_node_id = Some(pid);
                        let body_id = core.body_widget_id;
                        drop(core);
                        self.request_reveal(pid);
                        cx.invalidate_layout();
                        if let Some(bid) = body_id {
                            cx.invalidate_layout_by_id(bid);
                        }
                    }
                }
                true
            }
            KeyCode::Right => {
                let vr = &visible_rows[current_vi];
                if vr.has_children && !vr.expanded {
                    let node_id = vr.node_id;
                    let body_id = {
                        let mut core = self.core.borrow_mut();
                        core.hts.expand_by_id(node_id);
                        core.body_widget_id
                    };
                    cx.invalidate_layout();
                    if let Some(bid) = body_id {
                        cx.invalidate_layout_by_id(bid);
                    }
                }
                true
            }
            KeyCode::Tab => {
                // SPEC-HAL-260 §10: Tab navigates between editable value cells.
                // Minimal: absorb Tab to prevent framework Tab navigation leak.
                // Full Tab-to-next-editable implementation is a follow-up task.
                true
            }
            _ => false,
        }
    }

    fn handle_text_input(
        &mut self,
        cx: &mut EventContext,
        text_event: &crate::core::event::TextInputEvent,
    ) -> bool {
        eprintln!("[PE-HTINPUT] text={:?}", text_event.text,);
        if text_event.modifiers.ctrl || text_event.modifiers.alt || text_event.modifiers.meta {
            return false;
        }
        if text_event.text.len() != 1 {
            return false;
        }
        let ch = text_event.text.chars().next().unwrap();
        let key = match ch {
            'j' | 'J' => KeyCode::Down,
            'k' | 'K' => KeyCode::Up,
            'h' | 'H' => KeyCode::Left,
            'l' | 'L' => KeyCode::Right,
            'i' => {
                // Activate editing for the focused row (vim "insert" mode).
                return self.activate_editing(cx);
            }
            '/' | 'f' => {
                let filter_wid = self.core.borrow().filter_child_widget_id;
                if let Some(wid) = filter_wid {
                    cx.redirect_focus(wid);
                }
                return true;
            }
            _ => return false,
        };
        let ke = KeyEvent {
            key_code: key,
            is_down: true,
            is_repeat: false,
            modifiers: text_event.modifiers,
            text: None,
        };
        self.handle_keyboard(cx, &ke)
    }

    /// Activate editing for the currently focused row.
    ///
    /// Sets editing_node_id on core. Body layout syncs from core
    /// on the next layout pass.
    fn activate_editing(&mut self, cx: &mut EventContext) -> bool {
        let core = self.core.borrow();
        let focused_id = core.focused_node_id;
        drop(core);

        let Some(nid) = focused_id else {
            return false;
        };

        let should_activate = {
            let core = self.core.borrow();
            core.nodes.get(&nid).map_or(false, |p| {
                p.editable
                    && !matches!(p.value, PropertyValue::Section | PropertyValue::ReadOnly(_))
            })
        };

        if !should_activate {
            return false;
        }

        let mut core = self.core.borrow_mut();
        core.editing_node_id = Some(nid);
        core.cancel_node_id = Some(nid);
        core.editing_column = 0;
        let body_id = core.body_widget_id;
        drop(core);

        // Clear keybind capture from any previous editing session.
        self.core.borrow_mut().keybind_capture = false;

        // Check if KeyBinding — set keybind capture mode.
        let is_keybinding = self
            .core
            .borrow()
            .nodes
            .get(&nid)
            .map_or(false, |p| matches!(p.value, PropertyValue::KeyBinding(_)));
        if is_keybinding {
            self.core.borrow_mut().keybind_capture = true;
        }

        cx.invalidate_layout();
        if let Some(bid) = body_id {
            cx.invalidate_layout_by_id(bid);
        }
        true
    }

    /// Request a scroll-to-row reveal for the given node_id.
    fn request_reveal(&mut self, node_id: u64) {
        let mut core = self.core.borrow_mut();
        let rh = core.hts.row_height();
        if rh <= 0.0 {
            return;
        }
        let Some(sorted_index) = core.hts.index_of(node_id) else {
            return;
        };
        let row_top = sorted_index as f32 * rh;
        let row_bottom = row_top + rh;
        let scroll_y = core.hts.scroll_offset();
        let viewport_h = core.hts.viewport_height();
        if row_top < scroll_y {
            core.requested_scroll_y = Some(row_top);
        } else if row_bottom > scroll_y + viewport_h {
            core.requested_scroll_y = Some(row_bottom - viewport_h);
        }
    }
}

impl Default for PropertyEditor {
    fn default() -> Self {
        Self::new()
    }
}

/// External control handle for PropertyEditor.
///
/// Obtained via `PropertyEditor::handle()`. Can be stored and
/// used to control the PropertyEditor from outside the widget
/// tree — e.g., a filter TextField callback, or
/// Screen::handle_input for keyboard-driven filter toggle.
#[derive(Clone)]
pub struct PropertyEditorHandle {
    core: Rc<RefCell<PropertyEditorCore>>,
}

impl PropertyEditorHandle {
    /// Filter visible properties by label substring (case-insensitive).
    pub fn set_filter(&self, query: &str) {
        let q = if query.is_empty() {
            None
        } else {
            Some(query.to_lowercase())
        };
        let mut core = self.core.borrow_mut();
        core.filter_query = q;
        core.filter_revision += 1;
    }

    /// Clear the active filter. Shows all properties.
    pub fn clear_filter(&self) {
        let mut core = self.core.borrow_mut();
        core.filter_query = None;
        core.filter_revision += 1;
        core.pending_clear_filter_text = true;
    }

    /// Force re-read from the data source.
    pub fn invalidate_data(&self) {
        self.core.borrow_mut().data_revision = u64::MAX;
    }
}

impl Widget for PropertyEditor {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[crate::core::widget_tree::NodeId],
    ) -> LayoutResult {
        let w = constraints.max_width;
        let h = constraints.max_height;
        let header_h = self.header_height;
        let self_node = children.first().and_then(|c| cx.tree.parent(*c));

        // Resolve column geometry once at composite level.
        let sf = self.core.borrow().scale_factor;
        self.core.borrow_mut().hts.resolve_geometry(w, sf);

        // Create internal filter TextField on first layout if enabled.
        let filter_enabled = self.core.borrow().filter_enabled;
        let filter_h = if filter_enabled { 28.0 } else { 0.0 };

        if filter_enabled && self.core.borrow().filter_child_node.is_none() {
            if let Some(self_nid) = self_node {
                let mut filter_tf = TextField::new().with_placeholder("Filter properties...");
                filter_tf.set_select_all_on_capture(true);

                // Wire on_change to update filter query on core.
                let core_ref = self.core.clone();
                filter_tf.set_on_change(move |text| {
                    let mut core = core_ref.borrow_mut();
                    core.filter_query = if text.is_empty() {
                        None
                    } else {
                        Some(text.to_lowercase())
                    };
                    core.filter_revision += 1;
                });

                // Wire on_cancel (Escape) to clear filter.
                let core_ref2 = self.core.clone();
                filter_tf.set_on_cancel(move || {
                    let mut core = core_ref2.borrow_mut();
                    core.filter_query = None;
                    core.filter_revision += 1;
                    core.pending_clear_filter_text = true;
                });

                // Focus redirect: Enter and Escape return to PropertyEditor.
                // Get PropertyEditor's widget_id from its tree node.
                if let Some(pe_wid) = cx.tree.widget_id_for_node(self_nid) {
                    filter_tf.set_on_submit_redirect(pe_wid);
                    filter_tf.set_on_escape_redirect(pe_wid);
                    // Also store outer_widget_id so other code paths can use it.
                    self.core.borrow_mut().outer_widget_id = Some(pe_wid);
                }

                let child_node = cx.tree.add_child(self_nid, Box::new(filter_tf), None, 0);
                let wid = cx.tree.widget_id_for_node(child_node);
                self.core.borrow_mut().filter_child_node = Some(child_node);
                self.core.borrow_mut().filter_child_widget_id = wid;
            }
        }

        // Layout filter TextField (if present).
        if let Some(filter_node) = self.core.borrow().filter_child_node {
            let fc = Constraints::new(w, w, filter_h, filter_h);
            cx.layout_child(filter_node, fc);
            cx.set_child_rect(filter_node, RectF::new(0.0, 0.0, w, filter_h));
        }

        // If filter changed, mark scroll area dirty so body re-filters.
        let current_rev = self.core.borrow().filter_revision;
        if current_rev != self.last_filter_revision {
            self.last_filter_revision = current_rev;
            self.rebuild_hts_data();
            if let Some(sa_node) = self.core.borrow().scroll_area_node {
                cx.tree.mark_layout_dirty(sa_node);
            }
        }

        // Layout ScrollArea child below filter + header.
        let content_y = filter_h + header_h;
        let body_h = (h - content_y).max(0.0);

        // Identify the ScrollArea node — it's the child that
        // is NOT the filter. Store on first identification.
        let mut core = self.core.borrow_mut();
        if core.scroll_area_node.is_none() {
            let filter_node = core.filter_child_node;
            for &child in children {
                if Some(child) != filter_node {
                    core.scroll_area_node = Some(child);
                    break;
                }
            }
        }
        let scroll_node = core.scroll_area_node;
        drop(core);

        if let Some(sa_node) = scroll_node {
            let c = Constraints::new(w, w, body_h, body_h);
            cx.layout_child(sa_node, c);
            cx.set_child_rect(sa_node, RectF::new(0.0, content_y, w, body_h));
        }

        // Store filter_h for paint offset.
        self.core.borrow_mut().filter_bar_height = filter_h;

        let size = Size::new(w, h);
        LayoutResult::new(size, size)
    }

    fn paint(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        _children: &[crate::core::widget_tree::NodeId],
    ) {
        let theme = cx.theme;
        let header_h = self.header_height;
        self.core.borrow_mut().scale_factor = cx.scene.scale_factor();

        let filter_h = self.core.borrow().filter_bar_height;
        let header_y = rect.y + filter_h;

        // Header background.
        let header_rect = RectF::new(rect.x, header_y, rect.width, header_h);
        cx.scene.push_rect(
            header_rect,
            theme.colors.list.header_background,
            LAYER_CONTENT,
            None,
        );

        let core = self.core.borrow();
        let slots: Vec<_> = core.hts.column_layout().header_slots().collect();
        let titles: Vec<_> = slots
            .iter()
            .map(|s| core.column_titles.get(&s.column_id).cloned())
            .collect();
        let hovered_sep = core.hovered_separator;
        let active_sep = core.active_resize_separator;
        drop(core);

        let font_size = theme.typography.font_size;
        let text_padding = theme.list_geom.padding_x;
        let header_text_color = theme.colors.typography.secondary;
        let separator_color = theme.colors.borders.default;

        cx.scene.begin_clip(header_rect, None);
        let sf = cx.scene.scale_factor();
        let snapped_x = snap_to_physical(rect.x, sf);

        let slot_count = slots.len();
        for (i, (slot, title)) in slots.iter().zip(titles.iter()).enumerate() {
            let visual_x = snapped_x + slot.x;
            let sep_x = snap_to_physical(snapped_x + slot.x + slot.width - 1.0, sf);
            let cell_clip_w = (sep_x - visual_x).max(0.0);
            cx.scene
                .begin_clip(RectF::new(visual_x, header_y, cell_clip_w, header_h), None);

            if let Some(title) = title {
                let run = cx.text_engine.shape(title, font_size);
                let text_y = header_y + (header_h - run.height) / 2.0;
                let text_x = visual_x + text_padding;
                cx.text_engine
                    .draw(&run, text_x, text_y, header_text_color, cx.scene);
            }

            cx.scene.end_clip();

            if i < slot_count - 1 {
                let is_active = active_sep == Some(slot.column_id);
                let is_hovered = hovered_sep == Some(slot.column_id);
                let (sep_width, sep_color) = if is_active {
                    (2.0, theme.colors.borders.focus)
                } else if is_hovered {
                    (2.0, theme.colors.borders.default)
                } else {
                    (1.0, separator_color)
                };
                cx.scene.push_rect(
                    RectF::new(sep_x, header_y, sep_width, header_h),
                    sep_color,
                    LAYER_CONTENT + 1,
                    None,
                );
            }
        }

        cx.scene.end_clip();

        // Header bottom border.
        let border_y = snap_to_physical(header_y + header_h - 1.0, sf);
        cx.scene.push_rect(
            RectF::new(rect.x, border_y, rect.width, 1.0),
            separator_color,
            LAYER_CONTENT + 1,
            None,
        );
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if matches!(event, Event::Text(_) | Event::Key(_)) {
            eprintln!(
                "[PE-EVT] phase={:?} event={} editing={} wid={:?}",
                phase,
                match event {
                    Event::Text(te) => format!("Text({})", te.text),
                    Event::Key(ke) => format!("Key({:?},down={})", ke.key_code, ke.is_down),
                    _ => "other".into(),
                },
                self.core.borrow().editing_node_id.is_some(),
                cx.widget_id.0,
            );
        }

        // Capture outer widget ID for focus-return-on-filter-dismiss.
        if self.core.borrow().outer_widget_id.is_none() {
            self.core.borrow_mut().outer_widget_id = Some(cx.widget_id);
        }

        // Acquire framework focus on pointer interaction so key events
        // (Enter, Escape, vim nav) route to PropertyEditor.
        if let Event::Pointer(pe) = event {
            if matches!(
                pe.kind,
                PointerEventKind::Down | PointerEventKind::DoubleClick
            ) && pe.button == Some(PointerButton::Primary)
            {
                cx.request_focus();
            }
        }

        if phase == EventPhase::Target {
            let editing_active = self.core.borrow().editing_node_id.is_some();

            match event {
                Event::Key(ke) if ke.is_down && editing_active => {
                    // Keybind capture: intercept ALL keys except Escape.
                    if self.core.borrow().keybind_capture {
                        eprintln!(
                            "[KB-CAP] key={:?} mods=ctrl:{} alt:{} shift:{} meta:{}",
                            ke.key_code,
                            ke.modifiers.ctrl,
                            ke.modifiers.alt,
                            ke.modifiers.shift,
                            ke.modifiers.meta,
                        );
                        // Escape cancels keybind capture.
                        if ke.key_code == KeyCode::Escape {
                            let mut core = self.core.borrow_mut();
                            if let Some(nid) = core.editing_node_id.take() {
                                core.pending_cancel = Some(nid);
                                core.keybind_capture = false;
                                let body_id = core.body_widget_id;
                                drop(core);
                                cx.invalidate_layout();
                                if let Some(bid) = body_id {
                                    cx.invalidate_layout_by_id(bid);
                                }
                            }
                            return true;
                        }
                        // Skip modifier-only key presses.
                        if matches!(
                            ke.key_code,
                            KeyCode::Shift | KeyCode::Control | KeyCode::Alt | KeyCode::Meta
                        ) {
                            return true; // Consume but don't commit
                        }
                        // Backspace (no modifiers) clears the binding.
                        if ke.key_code == KeyCode::Backspace
                            && !ke.modifiers.ctrl
                            && !ke.modifiers.alt
                            && !ke.modifiers.shift
                            && !ke.modifiers.meta
                        {
                            let mut core = self.core.borrow_mut();
                            if let Some(nid) = core.editing_node_id.take() {
                                core.commit_value(nid, PropertyValue::KeyBinding(String::new()));
                                core.keybind_capture = false;
                                let body_id = core.body_widget_id;
                                drop(core);
                                cx.invalidate_layout();
                                if let Some(bid) = body_id {
                                    cx.invalidate_layout_by_id(bid);
                                }
                            }
                            return true;
                        }
                        // Capture this key combination as the binding.
                        let shortcut = Shortcut::from_key_and_modifiers(ke.key_code, ke.modifiers);
                        let binding_text = shortcut.to_display_string();
                        let mut core = self.core.borrow_mut();
                        if let Some(nid) = core.editing_node_id.take() {
                            core.commit_value(nid, PropertyValue::KeyBinding(binding_text));
                            core.keybind_capture = false;
                            let body_id = core.body_widget_id;
                            drop(core);
                            cx.invalidate_layout();
                            if let Some(bid) = body_id {
                                cx.invalidate_layout_by_id(bid);
                            }
                        }
                        return true;
                    }

                    // During editing: Enter commits, Escape cancels,
                    // all other keys forward to the editing widget.
                    match ke.key_code {
                        KeyCode::Enter => {
                            // Forward Enter to editing child FIRST.
                            // ComboBox needs this to convert its highlighted
                            // selection into committed_latch via attempt_commit().
                            // TextField ignores it (commit pipeline reads text directly).
                            let child_wid = self.core.borrow().editing_child_widget_id;
                            if let Some(wid) = child_wid {
                                cx.dispatch_to_child(wid, event, phase);
                            }
                            let mut core = self.core.borrow_mut();
                            if let Some(nid) = core.editing_node_id.take() {
                                core.pending_commit = Some(nid);
                                let body_id = core.body_widget_id;
                                drop(core);
                                cx.invalidate_layout();
                                if let Some(bid) = body_id {
                                    cx.invalidate_layout_by_id(bid);
                                }
                                return true;
                            }
                            return false;
                        }
                        KeyCode::Escape => {
                            let mut core = self.core.borrow_mut();
                            // Use cancel_node_id — NOT editing_node_id.
                            // editing_node_id may be None if Enter just
                            // took it for a failed validation commit.
                            let nid = core
                                .cancel_node_id
                                .take()
                                .or_else(|| core.editing_node_id.take());
                            if let Some(nid) = nid {
                                core.pending_cancel = Some(nid);
                                core.editing_node_id = None;
                                core.editing_child_widget_id = None;
                                core.validation_error = None;
                                core.cancel_node_id = None;
                                let body_id = core.body_widget_id;
                                drop(core);
                                cx.invalidate_layout();
                                if let Some(bid) = body_id {
                                    cx.invalidate_layout_by_id(bid);
                                }
                                return true;
                            }
                            return false;
                        }
                        _ => {
                            // Forward key to editing widget.
                            let child_wid = self.core.borrow().editing_child_widget_id;
                            if let Some(wid) = child_wid {
                                let handled = cx.dispatch_to_child(wid, event, phase);
                                if handled {
                                    return true;
                                }
                                // Child didn't handle it. Absorb navigation keys
                                // to prevent framework fallback from stealing focus.
                                return matches!(
                                    ke.key_code,
                                    KeyCode::Up
                                        | KeyCode::Down
                                        | KeyCode::Left
                                        | KeyCode::Right
                                        | KeyCode::Tab
                                );
                            }
                            return true;
                        }
                    }
                }
                Event::Key(ke) => {
                    // Not editing: normal keyboard navigation.
                    return self.handle_keyboard(cx, ke);
                }
                Event::Text(te) if editing_active => {
                    // Keybind capture: bare letter key (no modifiers).
                    if self.core.borrow().keybind_capture {
                        if !te.text.is_empty()
                            && !te.modifiers.ctrl
                            && !te.modifiers.alt
                            && !te.modifiers.meta
                        {
                            let ch = te.text.chars().next().unwrap();
                            let shortcut = Shortcut::key_only(KeyCode::Character(ch));
                            let binding_text = shortcut.to_display_string();
                            let mut core = self.core.borrow_mut();
                            if let Some(nid) = core.editing_node_id.take() {
                                core.commit_value(nid, PropertyValue::KeyBinding(binding_text));
                                core.keybind_capture = false;
                                let body_id = core.body_widget_id;
                                drop(core);
                                cx.invalidate_layout();
                                if let Some(bid) = body_id {
                                    cx.invalidate_layout_by_id(bid);
                                }
                            }
                            return true;
                        }
                        return true; // Consume all text during keybind capture
                    }
                    // 'i' on ComboBox (Bool/Choice): commit highlighted or close.
                    // Text-based properties forward 'i' literally to TextField.
                    if te.text == "i" {
                        let is_combo = {
                            let core = self.core.borrow();
                            core.editing_node_id.and_then(|nid| {
                                core.nodes.get(&nid).map(|p| {
                                    matches!(
                                        p.value,
                                        PropertyValue::Bool(_) | PropertyValue::Choice { .. }
                                    )
                                })
                            })
                        };
                        if is_combo == Some(true) {
                            // Forward 'i' to ComboBox — commits highlighted
                            // selection or closes popup if nothing highlighted.
                            let child_wid = self.core.borrow().editing_child_widget_id;
                            if let Some(wid) = child_wid {
                                cx.dispatch_to_child(wid, event, phase);
                            }
                            // Trigger commit pipeline — same path as Enter.
                            // With committed_latch: commits value, clears editing.
                            // Without latch: no commit, still clears editing.
                            let mut core = self.core.borrow_mut();
                            if let Some(nid) = core.editing_node_id.take() {
                                core.pending_commit = Some(nid);
                                let body_id = core.body_widget_id;
                                drop(core);
                                cx.invalidate_layout();
                                if let Some(bid) = body_id {
                                    cx.invalidate_layout_by_id(bid);
                                }
                                return true;
                            }
                        }
                    }
                    // During editing: forward text to editing widget.
                    let child_wid = self.core.borrow().editing_child_widget_id;
                    if let Some(wid) = child_wid {
                        return cx.dispatch_to_child(wid, event, phase);
                    }
                    return false;
                }
                Event::Text(te) => {
                    // Not editing: vim navigation.
                    return self.handle_text_input(cx, te);
                }
                _ => {}
            }
        }

        let Event::Pointer(pe) = event else {
            return false;
        };

        match pe.kind {
            PointerEventKind::Move => match self.resize_state {
                ResizeState::Idle => {
                    if phase != EventPhase::Target && phase != EventPhase::Bubble {
                        return false;
                    }
                    if cx.has_pointer_capture() {
                        return false;
                    }
                    let Some(rect) = cx.widget_global_rect() else {
                        return false;
                    };
                    let local_x = pe.global_pos.0 - rect.x;
                    let hit_sep = self.hit_test_separator(local_x);
                    self.core.borrow_mut().hovered_separator = hit_sep;
                    if hit_sep.is_some() {
                        cx.request_cursor(CursorIcon::ColResize);
                    }
                    false
                }
                ResizeState::Armed {
                    column_id,
                    start_x,
                    initial_width,
                } => {
                    self.resize_state = ResizeState::Dragging {
                        column_id,
                        start_x,
                        initial_width,
                    };
                    cx.capture_pointer(PointerButton::Primary);
                    let delta_x = pe.global_pos.0 - start_x;
                    let new_width = initial_width + delta_x;
                    self.apply_column_width(column_id, new_width);
                    cx.invalidate_layout();
                    if let Some(body_id) = self.core.borrow().body_widget_id {
                        cx.invalidate_layout_by_id(body_id);
                    }
                    cx.request_continuous_frames();
                    cx.request_cursor(CursorIcon::ColResize);
                    true
                }
                ResizeState::Dragging {
                    column_id,
                    start_x,
                    initial_width,
                } => {
                    if phase != EventPhase::Capture && phase != EventPhase::Target {
                        return false;
                    }
                    let delta_x = pe.global_pos.0 - start_x;
                    let new_width = initial_width + delta_x;
                    self.apply_column_width(column_id, new_width);
                    cx.invalidate_layout();
                    if let Some(body_id) = self.core.borrow().body_widget_id {
                        cx.invalidate_layout_by_id(body_id);
                    }
                    cx.request_continuous_frames();
                    cx.request_cursor(CursorIcon::ColResize);
                    true
                }
            },
            PointerEventKind::Down => {
                if pe.button != Some(PointerButton::Primary) {
                    return false;
                }
                if !matches!(self.resize_state, ResizeState::Idle) {
                    return false;
                }
                if phase != EventPhase::Target && phase != EventPhase::Bubble {
                    return false;
                }
                if cx.has_pointer_capture() {
                    return false;
                }
                let Some(rect) = cx.widget_global_rect() else {
                    return false;
                };
                let local_x = pe.global_pos.0 - rect.x;
                let Some(column_id) = self.hit_test_separator(local_x) else {
                    return false;
                };
                let initial_width = self.get_column_width(column_id).unwrap_or(100.0);
                self.resize_state = ResizeState::Armed {
                    column_id,
                    start_x: pe.global_pos.0,
                    initial_width,
                };
                self.core.borrow_mut().active_resize_separator = Some(column_id);
                cx.request_cursor(CursorIcon::ColResize);
                true
            }
            PointerEventKind::Up => {
                if pe.button != Some(PointerButton::Primary) {
                    return false;
                }
                match self.resize_state {
                    ResizeState::Dragging { .. } => {
                        if phase == EventPhase::Capture || phase == EventPhase::Target {
                            cx.release_pointer();
                            self.finalize_resize();
                            return true;
                        }
                        false
                    }
                    ResizeState::Armed { .. } => {
                        if phase == EventPhase::Target || phase == EventPhase::Bubble {
                            self.finalize_resize();
                            return true;
                        }
                        false
                    }
                    ResizeState::Idle => false,
                }
            }
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "PropertyEditor"
    }

    fn focusable(&self) -> bool {
        true
    }

    fn on_focus(&mut self, cx: &mut EventContext) {
        self.core.borrow_mut().focused = true;
        cx.invalidate_layout();
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        self.core.borrow_mut().focused = false;
        if !matches!(self.resize_state, ResizeState::Idle) {
            if matches!(self.resize_state, ResizeState::Dragging { .. }) {
                cx.release_pointer();
            }
            self.cancel_resize();
        }
        cx.invalidate_layout();
    }
}

impl WidgetDowncast for PropertyEditor {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

// =============================================================================
// PropertyEditorBody (content widget inside ScrollArea).
// =============================================================================

/// Inner body widget — paints rows, handles row clicks + disclosure clicks.
pub struct PropertyEditorBody {
    id: WidgetInternalId,
    core: Rc<RefCell<PropertyEditorCore>>,
    visible_rows: Vec<VisibleRow>,
    first_sorted: usize,
    viewport_height: f32,
    content_height: f32,
    /// Mounted value cell widgets, keyed by node_id.
    /// Created when a row becomes visible, removed when off-screen.
    value_widgets: HashMap<u64, NodeId>,
    /// Node ID of the value widget that currently has focus (if any).
    editing_node_id: Option<u64>,
    /// Original value text before editing started. Used for Escape revert.
    editing_original_text: Option<String>,
    /// Pending commit: set by event handler, consumed by layout.
    pending_commit: Option<u64>,
    /// Pending cancel: set by event handler, consumed by layout.
    pending_cancel: Option<u64>,
}

impl PropertyEditorBody {
    fn new(core: Rc<RefCell<PropertyEditorCore>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            core,
            visible_rows: Vec::new(),
            first_sorted: 0,
            viewport_height: 0.0,
            content_height: 0.0,
            value_widgets: HashMap::new(),
            editing_node_id: None,
            editing_original_text: None,
            pending_commit: None,
            pending_cancel: None,
        }
    }

    /// Hit-test viewport-local Y → visible row index.
    fn hit_test_row(&self, local_y: f32) -> Option<usize> {
        let core = self.core.borrow();
        let row_height = core.hts.row_height();
        let scroll_offset = core.hts.scroll_offset();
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

    /// Whether the local_x lies on a column separator (allow bubble for resize).
    fn is_on_separator(&self, local_x: f32) -> bool {
        let core = self.core.borrow();
        let Some(layout) = core.hts.try_column_layout() else {
            return false;
        };
        let slots: Vec<_> = layout.header_slots().collect();
        drop(core);
        if slots.len() <= 1 {
            return false;
        }
        slots[..slots.len() - 1]
            .iter()
            .any(|slot| (local_x - (slot.x + slot.width - 1.0)).abs() <= SEPARATOR_HIT_HALF_WIDTH)
    }

    /// Whether `local_x` lies on the disclosure hit box for the given visible row.
    fn is_on_disclosure(&self, local_x: f32, vi: usize) -> bool {
        if vi >= self.visible_rows.len() {
            return false;
        }
        let vr = &self.visible_rows[vi];
        if !vr.has_children {
            return false;
        }
        let core = self.core.borrow();
        let name_col_id = core.name_column_id;
        let layout = match core.hts.try_column_layout() {
            Some(l) => l,
            None => return false,
        };
        let name_slot = match layout.body_slots().find(|s| s.column_id == name_col_id) {
            Some(s) => s,
            None => return false,
        };
        let indent = vr.depth as f32 * TREE_INDENT_STEP;
        let bx = name_slot.x + indent + (TREE_INDENT_STEP - TREE_CONTROL_WIDTH) * 0.5;
        local_x >= bx && local_x < bx + TREE_CONTROL_WIDTH
    }
}

impl Widget for PropertyEditorBody {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[crate::core::widget_tree::NodeId],
    ) -> LayoutResult {
        let available_width = constraints.max_width;
        let available_height = constraints.max_height;

        // Clear filter TextField text when filter was dismissed.
        if self.core.borrow().pending_clear_filter_text {
            let wid = self.core.borrow().filter_child_widget_id;
            if let Some(wid) = wid {
                if let Some(node_id) = cx.tree.find_node_by_widget_id(wid) {
                    if let Some(node) = cx.tree.node_mut(node_id) {
                        if let Some(tf) = node.widget.as_any_mut().downcast_mut::<TextField>() {
                            tf.set_text("");
                        }
                    }
                }
            }
            self.core.borrow_mut().pending_clear_filter_text = false;
        }

        let mut core = self.core.borrow_mut();
        core.hts.set_viewport_height(available_height);

        let visible = core.hts.visible_rows();
        let row_height = core.hts.row_height();
        let scroll_offset = core.hts.scroll_offset();
        let content_width = core.hts.column_layout().total_width();
        drop(core);

        self.visible_rows = visible;

        self.first_sorted = if row_height > 0.0 {
            (scroll_offset / row_height).floor() as usize
        } else {
            0
        };
        self.viewport_height = available_height;
        let content_height = self.visible_rows.len() as f32 * row_height;
        self.content_height = content_height;

        // ---------------------------------------------------------------------
        // SPEC-HAL-260 §6.2: View/edit mode — mount widgets only for
        //   - Bool: always Checkbox (immediate single-click toggle)
        //   - editing_node_id: the currently active inline editor
        // All other visible rows render as plain text in paint().
        // ---------------------------------------------------------------------
        let self_node_id = cx
            .current_node()
            .expect("PropertyEditorBody must have current_node during layout");

        // Register body_widget_id on core so outer PropertyEditor can
        // invalidate body layout from keyboard handlers (activate_editing).
        // Must happen in layout, not handle_event — keyboard-only paths
        // never route events to body (events go to the focused outer PE).
        if self.core.borrow().body_widget_id.is_none() {
            if let Some(wid) = cx.tree.widget_id_for_node(self_node_id) {
                self.core.borrow_mut().body_widget_id = Some(wid);
            }
        }

        // ---------------------------------------------------------------------
        // SPEC-HAL-260 §6.2: Process pending commit/cancel (from Enter/Escape).
        //
        // Read pending actions from core (set by outer PropertyEditor) OR from
        // body-local fields (set by body's Bubble handler). Process before the
        // mount/unmount diff so the widget is unmounted on the same frame.
        // ---------------------------------------------------------------------
        // Auto-commit: poll mounted ComboBox for committed value.
        // When the user selects from dropdown, ComboBox sets the latch.
        // No Enter needed — commit immediately.
        if let Some(nid) = self.editing_node_id {
            if let Some(&child_node) = self.value_widgets.get(&nid) {
                let committed = cx
                    .tree
                    .node_mut(child_node)
                    .and_then(|n| n.widget.as_any_mut().downcast_mut::<ComboBox>())
                    .and_then(|cb| cb.take_committed());

                if let Some(cv) = committed {
                    // Determine the PropertyValue from the committed option.
                    let original = self.core.borrow().nodes.get(&nid).map(|n| n.value.clone());
                    let new_value = match original.as_ref() {
                        Some(PropertyValue::Bool(_)) => match cv {
                            CommittedValue::ExistingOption(id) => {
                                Some(PropertyValue::Bool(id.raw() == 1))
                            }
                            _ => None,
                        },
                        Some(PropertyValue::Choice { options, .. }) => match cv {
                            CommittedValue::ExistingOption(id) => {
                                let idx = id.raw() as usize;
                                if idx < options.len() {
                                    Some(PropertyValue::Choice {
                                        selected: idx,
                                        options: options.clone(),
                                    })
                                } else {
                                    None
                                }
                            }
                            _ => None,
                        },
                        _ => None,
                    };
                    let mut keep_editing = false;
                    if let Some(val) = new_value {
                        // Validate before commit. If invalid, keep editing open.
                        let validation_error = {
                            let core = self.core.borrow();
                            if let Some(ds) = &core.data_source {
                                ds.borrow().validate(nid, &val)
                            } else {
                                None
                            }
                        };
                        if let Some(error) = validation_error {
                            self.core.borrow_mut().validation_error = Some(error);
                            keep_editing = true;
                        } else {
                            self.core.borrow_mut().validation_error = None;
                            self.core.borrow_mut().commit_value(nid, val);
                        }
                    }
                    if !keep_editing {
                        // Clear editing state — selection is the commit.
                        self.editing_node_id = None;
                        self.editing_original_text = None;
                        {
                            let mut core = self.core.borrow_mut();
                            core.editing_node_id = None;
                            core.editing_child_widget_id = None;
                            core.editing_column = 0;
                        }
                    } else {
                        self.core.borrow_mut().editing_node_id = Some(nid);
                    }
                }
            }
        }

        let pending_commit = self
            .core
            .borrow_mut()
            .pending_commit
            .take()
            .or_else(|| self.pending_commit.take());
        let pending_cancel = self
            .core
            .borrow_mut()
            .pending_cancel
            .take()
            .or_else(|| self.pending_cancel.take());

        if let Some(nid) = pending_commit {
            let mut keep_editing = false;
            if let Some(&child_node) = self.value_widgets.get(&nid) {
                let original_value = self.core.borrow().nodes.get(&nid).map(|n| n.value.clone());
                if let Some(original) = original_value {
                    let new_value = match &original {
                        PropertyValue::String(_) => cx
                            .tree
                            .node(child_node)
                            .and_then(|n| n.widget.as_any().downcast_ref::<TextField>())
                            .map(|tf| PropertyValue::String(tf.text().to_string())),
                        PropertyValue::Integer(_) => cx
                            .tree
                            .node(child_node)
                            .and_then(|n| n.widget.as_any().downcast_ref::<TextField>())
                            .and_then(|tf| tf.text().parse::<i64>().ok())
                            .map(PropertyValue::Integer),
                        PropertyValue::Float(_) => cx
                            .tree
                            .node(child_node)
                            .and_then(|n| n.widget.as_any().downcast_ref::<TextField>())
                            .and_then(|tf| tf.text().parse::<f64>().ok())
                            .map(PropertyValue::Float),
                        PropertyValue::KeyBinding(_) => cx
                            .tree
                            .node(child_node)
                            .and_then(|n| n.widget.as_any().downcast_ref::<TextField>())
                            .map(|tf| PropertyValue::KeyBinding(tf.text().to_string())),
                        PropertyValue::Color(_) => cx
                            .tree
                            .node(child_node)
                            .and_then(|n| n.widget.as_any().downcast_ref::<TextField>())
                            .and_then(|tf| {
                                let text = tf.text();
                                let hex = text.trim_start_matches('#');
                                u32::from_str_radix(hex, 16).ok().map(|v| {
                                    PropertyValue::Color(crate::core::paint::Color::from_hex(v))
                                })
                            }),
                        PropertyValue::Bool(_) => {
                            let committed = cx
                                .tree
                                .node_mut(child_node)
                                .and_then(|n| n.widget.as_any_mut().downcast_mut::<ComboBox>())
                                .and_then(|cb| cb.take_committed());
                            committed.and_then(|cv| match cv {
                                CommittedValue::ExistingOption(id) => {
                                    Some(PropertyValue::Bool(id.raw() == 1))
                                }
                                CommittedValue::CustomValue(_) => None,
                            })
                        }
                        PropertyValue::Choice { options, .. } => {
                            let committed = cx
                                .tree
                                .node_mut(child_node)
                                .and_then(|n| n.widget.as_any_mut().downcast_mut::<ComboBox>())
                                .and_then(|cb| cb.take_committed());
                            committed.and_then(|cv| match cv {
                                CommittedValue::ExistingOption(id) => {
                                    let idx = id.raw() as usize;
                                    if idx < options.len() {
                                        Some(PropertyValue::Choice {
                                            selected: idx,
                                            options: options.clone(),
                                        })
                                    } else {
                                        None
                                    }
                                }
                                CommittedValue::CustomValue(_) => None,
                            })
                        }
                        _ => None,
                    };
                    if let Some(val) = new_value {
                        // Validate before commit. If validation fails, store
                        // the error and keep the editor open so the user can
                        // fix the value.
                        let validation_error = {
                            let core = self.core.borrow();
                            if let Some(ds) = &core.data_source {
                                ds.borrow().validate(nid, &val)
                            } else {
                                None
                            }
                        };

                        if let Some(error) = validation_error {
                            self.core.borrow_mut().validation_error = Some(error);
                            keep_editing = true;
                        } else {
                            self.core.borrow_mut().validation_error = None;
                            self.core.borrow_mut().commit_value(nid, val);
                        }
                    }
                }
            }
            if !keep_editing {
                // Clear editing state after commit (or when there is nothing to commit).
                self.editing_node_id = None;
                self.editing_original_text = None;
                {
                    let mut core = self.core.borrow_mut();
                    core.editing_child_widget_id = None;
                    core.keybind_capture = false;
                    core.editing_column = 0;
                    core.cancel_node_id = None;
                }
            } else {
                // Validation failed — restore core editing_node_id
                // so Escape can find it and cancel.
                self.core.borrow_mut().editing_node_id = Some(nid);
            }
            let _ = nid;
        }

        if let Some(_nid) = pending_cancel {
            // Clear editing state. Widget will be unmounted in the
            // mount/unmount diff below (editing_nid is None).
            self.editing_node_id = None;
            self.editing_original_text = None;
            {
                let mut core = self.core.borrow_mut();
                core.editing_child_widget_id = None;
                core.keybind_capture = false;
                core.editing_column = 0;
            }
        }

        // Sync editing state from core (set by outer for keyboard activation).
        if self.editing_node_id.is_none() {
            let core = self.core.borrow();
            if let Some(nid) = core.editing_node_id {
                self.editing_node_id = Some(nid);
                // Read original text from node map for cancel support.
                self.editing_original_text = core.nodes.get(&nid).map(|n| n.value.display_text());
            }
        }

        let editing_nid = self.editing_node_id;

        // Only mount a widget for the row being edited.
        // All other rows render as text in paint().
        let mut needs_widget: std::collections::HashSet<u64> = std::collections::HashSet::new();
        if let Some(nid) = editing_nid {
            // Only if this node is in the visible set.
            if self.visible_rows.iter().any(|vr| vr.node_id == nid) {
                needs_widget.insert(nid);
            }
        }

        // Unmount stale widgets.
        let stale: Vec<u64> = self
            .value_widgets
            .keys()
            .copied()
            .filter(|id| !needs_widget.contains(id))
            .collect();
        for id in stale {
            if let Some(child_node) = self.value_widgets.remove(&id) {
                cx.tree.remove_node(child_node);
            }
        }

        // Mount widget for editing node if not already mounted.
        if let Some(nid) = editing_nid {
            if !self.value_widgets.contains_key(&nid) {
                let widget_opt = {
                    let core = self.core.borrow();
                    core.nodes
                        .get(&nid)
                        .and_then(|p| create_edit_widget(&p.value))
                };
                if let Some(mut widget) = widget_opt {
                    // Wire TextField submit/cancel callbacks.
                    if let Some(tf) = widget.as_any_mut().downcast_mut::<TextField>() {
                        let core_ref = self.core.clone();
                        let node_id = nid;
                        tf.set_on_submit(move |_text| {
                            let mut core = core_ref.borrow_mut();
                            core.pending_commit = Some(node_id);
                            core.editing_node_id = None;
                        });
                        let core_ref2 = self.core.clone();
                        let node_id2 = nid;
                        tf.set_on_cancel(move || {
                            let mut core = core_ref2.borrow_mut();
                            core.pending_cancel = Some(node_id2);
                            core.editing_node_id = None;
                        });
                        tf.set_start_captured(true);
                        eprintln!(
                            "[PE-ACTIVATE-DIAG] #1 PE body mount: set_start_captured(true) called for editing nid={:?}",
                            nid
                        );
                        // Set input filter based on value type.
                        {
                            let core = self.core.borrow();
                            if let Some(prop) = core.nodes.get(&nid) {
                                match &prop.value {
                                    PropertyValue::Integer(_) => {
                                        tf.set_input_filter(|c| c.is_ascii_digit() || c == '-');
                                    }
                                    PropertyValue::Float(_) => {
                                        tf.set_input_filter(|c| {
                                            c.is_ascii_digit() || c == '.' || c == '-'
                                        });
                                    }
                                    PropertyValue::Color(_) => {
                                        tf.set_input_filter(|c| c.is_ascii_hexdigit() || c == '#');
                                    }
                                    _ => {} // String, KeyBinding: accept all
                                }
                            }
                        }
                    }

                    let child_node = cx.tree.add_child(self_node_id, widget, None, 0);
                    self.value_widgets.insert(nid, child_node);
                    if let Some(wid) = cx.tree.widget_id_for_node(child_node) {
                        self.core.borrow_mut().editing_child_widget_id = Some(wid);
                    }
                    // Auto-open ComboBox dropdown on activation.
                    if let Some(node) = cx.tree.node_mut(child_node) {
                        if let Some(cb) = node.widget.as_any_mut().downcast_mut::<ComboBox>() {
                            cb.open_popup();
                        }
                    }
                }
            }
        }

        // Position each mounted value widget within its row's editing-column cell.
        let editing_slot = {
            let core = self.core.borrow();
            let col_idx = core.editing_column;
            let value_col_id = core
                .value_column_ids
                .get(col_idx)
                .copied()
                .unwrap_or(core.value_column_id);
            core.hts
                .try_column_layout()
                .and_then(|l| l.body_slots().find(|s| s.column_id == value_col_id))
        };

        if let Some(slot) = editing_slot {
            let first_sorted = self.first_sorted;
            for (i, vr) in self.visible_rows.iter().enumerate() {
                if let Some(&child_node) = self.value_widgets.get(&vr.node_id) {
                    let mut cell_x = slot.x;
                    let cell_y = (first_sorted + i) as f32 * row_height;
                    let mut cell_w = slot.width;
                    let cell_h = row_height;

                    // Color rows: offset widget to leave room for swatch.
                    let is_color = self
                        .core
                        .borrow()
                        .nodes
                        .get(&vr.node_id)
                        .map_or(false, |p| matches!(p.value, PropertyValue::Color(_)));
                    if is_color {
                        let swatch_size = row_height - 6.0;
                        let text_padding = cx.theme.list_geom.padding_x;
                        let swatch_offset = text_padding + swatch_size + 4.0;
                        cell_x += swatch_offset;
                        cell_w -= swatch_offset;
                    }

                    let cell_constraints = Constraints::tight(Size::new(cell_w, cell_h));
                    cx.layout_child(child_node, cell_constraints);
                    cx.set_child_rect(child_node, RectF::new(cell_x, cell_y, cell_w, cell_h));
                }
            }
        }

        let size = Size::new(available_width, available_height);
        let content_size = Size::new(content_width, content_height);
        LayoutResult::new(size, content_size)
    }

    fn paint(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        _children: &[crate::core::widget_tree::NodeId],
    ) {
        let theme = cx.theme;
        let font_size = theme.typography.font_size;

        let content_width = self.core.borrow().hts.column_layout().total_width();
        let row_bg_width = content_width.max(rect.width);

        // Default body background spanning full content extent.
        cx.scene.push_rect(
            RectF::new(
                rect.x,
                rect.y,
                row_bg_width,
                self.content_height.max(rect.height),
            ),
            theme.colors.list.row_background,
            LAYER_CONTENT - 2,
            None,
        );

        if self.visible_rows.is_empty() {
            return;
        }

        let core = self.core.borrow();
        let row_height = core.hts.row_height();
        let name_col_id = core.name_column_id;
        let value_column_ids: Vec<ColumnId> = core.value_column_ids.clone();
        let editing_column = core.editing_column;
        let data_source = core.data_source.clone();
        let validation_error = core.validation_error.clone();
        let slots: Vec<_> = core.hts.column_layout().body_slots().collect();
        let sep_slots: Vec<_> = core.hts.column_layout().header_slots().collect();
        let hovered_sep = core.hovered_separator;
        let active_sep = core.active_resize_separator;
        let scroll_y = core.hts.scroll_offset();
        let focused_node_id = core.focused_node_id;
        let core_focused = core.focused;

        let first_sorted = self.first_sorted;

        let sf = cx.scene.scale_factor();
        let base_x = rect.x;
        let snapped_y = snap_to_physical(rect.y, sf);
        let row_y_abs = |vi: usize| -> f32 { snapped_y + (first_sorted + vi) as f32 * row_height };

        let name_slot = slots.iter().find(|s| s.column_id == name_col_id).copied();

        let list_colors = &theme.colors.list;

        // Pass 1: Section row backgrounds (header-style strip across full width)
        // and focus/alternating backgrounds.
        for (i, vr) in self.visible_rows.iter().enumerate() {
            let row_y = row_y_abs(i);
            let row_rect = RectF::new(base_x, row_y, row_bg_width, row_height);

            // Section header background.
            let is_section = self
                .core
                .borrow()
                .nodes
                .get(&vr.node_id)
                .map(|n| n.value.is_section())
                .unwrap_or(false);
            if is_section {
                cx.scene.push_rect(
                    row_rect,
                    theme.colors.list.header_background,
                    LAYER_CONTENT - 2,
                    None,
                );
            } else if (first_sorted + i) % 2 == 1 {
                // Alternating row background — subtle stripe via row_selected_inactive
                // is too heavy; reuse header_background at lower opacity isn't trivial.
                // Use the existing list striping via row_background_alt when available;
                // otherwise leave the default bg painted earlier.
                // Halcyon's theme doesn't ship a separate alt color universally;
                // fall back to subtle border tint at low alpha for visibility.
                let mut alt = theme.colors.borders.subtle;
                alt.a = 0.25;
                cx.scene.push_rect(row_rect, alt, LAYER_CONTENT - 2, None);
            }

            if focused_node_id == Some(vr.node_id) {
                let sel_color = if core_focused {
                    list_colors.row_selected
                } else {
                    list_colors.row_selected_inactive
                };
                cx.scene
                    .push_rect(row_rect, sel_color, LAYER_CONTENT - 2, None);
                cx.scene.push_border_rect(
                    row_rect,
                    theme.colors.borders.focus,
                    1.0,
                    LAYER_CONTENT,
                    None,
                );
            }
        }

        // Pass 3: Per-row content (label, disclosure, value text).
        let text_padding = theme.list_geom.padding_x;

        for (i, vr) in self.visible_rows.iter().enumerate() {
            let row_y = row_y_abs(i);
            let indent = vr.depth as f32 * TREE_INDENT_STEP;
            let is_focused_row = focused_node_id == Some(vr.node_id);
            let text_color = if is_focused_row {
                list_colors.text_selected
            } else {
                list_colors.text
            };

            let prop = self.core.borrow().nodes.get(&vr.node_id).map(|n| {
                (
                    n.value.is_section(),
                    n.value.display_text(),
                    matches!(n.value, PropertyValue::ReadOnly(_)),
                )
            });
            let (is_section, value_text, is_readonly) =
                prop.unwrap_or((false, String::new(), false));

            // --- Name column ---
            if let Some(slot) = name_slot {
                let cell_x = base_x + slot.x;
                let col_sep_x = snap_to_physical(base_x + slot.x + slot.width - 1.0, sf);
                let cell_clip_w = (col_sep_x - cell_x).max(0.0);
                let cell_rect = RectF::new(cell_x, row_y, cell_clip_w, row_height);
                cx.scene.begin_clip(cell_rect, None);

                if vr.has_children && core.tree_chrome.show_disclosure {
                    let bx = cell_x + indent + (TREE_INDENT_STEP - TREE_CONTROL_WIDTH) * 0.5;
                    let by = row_y;
                    let disc_rect = RectF::new(bx, by, TREE_CONTROL_WIDTH, row_height);
                    paint_disclosure_indicator(cx, disc_rect, vr.expanded, LAYER_CONTENT);
                }

                let label_x = if vr.has_children {
                    cell_x + indent + TREE_INDENT_STEP
                } else {
                    cell_x + indent + TREE_INDENT_STEP
                };
                let max_w = slot.width - indent - TREE_INDENT_STEP;
                if max_w > 0.0 && !vr.label.is_empty() {
                    // SPEC-HAL-260 §10: Section headers use full-contrast text
                    // for clearer visual hierarchy.
                    let label_color = if is_section {
                        theme.colors.list.text
                    } else {
                        text_color
                    };
                    let run = cx.text_engine.shape(&vr.label, font_size);
                    let text_y = row_y + (row_height - run.height) / 2.0;
                    cx.text_engine
                        .draw(&run, label_x, text_y, label_color, cx.scene);
                }

                cx.scene.end_clip();
            }

            // SPEC-HAL-260 §10: Subtle bottom separator under section rows.
            if is_section {
                let sep_y = snap_to_physical(row_y + row_height - 1.0, sf);
                cx.scene.push_rect(
                    RectF::new(base_x, sep_y, row_bg_width, 1.0),
                    theme.colors.borders.subtle,
                    LAYER_CONTENT,
                    None,
                );
            }

            // --- Value columns (skipped for sections) ---
            // SPEC-HAL-260 §6: When a value widget is mounted for this row,
            // the widget paints itself in the editing column. Other columns
            // still render text. For column 0 we use prop.value.display_text();
            // for column N>0 we ask the data source for cell_value(node_id, N).
            if !is_section {
                let widget_mounted = self.value_widgets.contains_key(&vr.node_id);
                for (col_idx, vid) in value_column_ids.iter().enumerate() {
                    let Some(slot) = slots.iter().find(|s| s.column_id == *vid).copied() else {
                        continue;
                    };
                    let cell_x = base_x + slot.x;

                    let mut swatch_offset = 0.0f32;
                    // Color swatch: paint even when editing widget is mounted.
                    if col_idx == 0 {
                        let swatch_color =
                            self.core.borrow().nodes.get(&vr.node_id).and_then(|p| {
                                if let PropertyValue::Color(c) = &p.value {
                                    Some(*c)
                                } else {
                                    None
                                }
                            });
                        if let Some(c) = swatch_color {
                            let swatch_size = row_height - 6.0;
                            let swatch_x = cell_x + text_padding;
                            let swatch_y = row_y + (row_height - swatch_size) / 2.0;
                            cx.scene.push_rect(
                                RectF::new(swatch_x, swatch_y, swatch_size, swatch_size),
                                c,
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
                    }

                    // Skip painting TEXT for the column where an editing widget is mounted.
                    if widget_mounted && col_idx == editing_column {
                        continue;
                    }
                    let col_sep_x = snap_to_physical(base_x + slot.x + slot.width - 1.0, sf);
                    let cell_clip_w = (col_sep_x - cell_x).max(0.0);
                    let cell_rect = RectF::new(cell_x, row_y, cell_clip_w, row_height);
                    cx.scene.begin_clip(cell_rect, None);

                    // Compute the display text and readonly-ness for this cell.
                    let (display_for_cell, cell_is_readonly) = if col_idx == 0 {
                        (value_text.clone(), is_readonly)
                    } else {
                        match data_source
                            .as_ref()
                            .and_then(|ds| ds.borrow().cell_value(vr.node_id, col_idx))
                        {
                            Some(v) => {
                                let ro = matches!(v, PropertyValue::ReadOnly(_));
                                (v.display_text(), ro)
                            }
                            None => (String::new(), false),
                        }
                    };

                    // Keybind capture prompt only applies to the editing column.
                    let keybind_prompt = core.keybind_capture
                        && self.editing_node_id == Some(vr.node_id)
                        && col_idx == editing_column;
                    let display = if keybind_prompt {
                        "Press a key combination...".to_string()
                    } else {
                        display_for_cell
                    };

                    if !display.is_empty() {
                        let value_color = if keybind_prompt {
                            theme.colors.typography.muted
                        } else if cell_is_readonly {
                            theme.colors.typography.secondary
                        } else {
                            text_color
                        };
                        let run = cx.text_engine.shape(&display, font_size);
                        let text_y = row_y + (row_height - run.height) / 2.0;
                        let text_x = cell_x + text_padding + swatch_offset;
                        cx.text_engine
                            .draw(&run, text_x, text_y, value_color, cx.scene);
                    }

                    cx.scene.end_clip();
                }
            }
        }

        // Pass 4: Column separators (body coords match header).
        {
            let inter_column_slots = &sep_slots[..sep_slots.len().saturating_sub(1)];
            for slot in inter_column_slots {
                let is_active = active_sep == Some(slot.column_id);
                let is_hovered = hovered_sep == Some(slot.column_id);
                if is_active || is_hovered {
                    continue;
                }
                let sep_x = snap_to_physical(base_x + slot.x + slot.width - 1.0, sf);
                cx.scene.push_rect(
                    RectF::new(sep_x, rect.y + scroll_y, 1.0, rect.height),
                    cx.theme.colors.borders.subtle,
                    LAYER_CONTENT + 1,
                    None,
                );
            }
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
                cx.scene.push_rect(
                    RectF::new(sep_x, rect.y + scroll_y, sep_w, rect.height),
                    sep_color,
                    LAYER_CONTENT + 2,
                    None,
                );
            }
        }

        drop(core);
    }

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, _tree_widget_id: TreeWidgetId) {
        let core = self.core.borrow();
        let error = match &core.validation_error {
            Some(e) => e.clone(),
            None => return,
        };
        let editing_nid = match self.editing_node_id {
            Some(nid) => nid,
            None => return,
        };

        // Find the visible row for the editing node.
        let vi = match self
            .visible_rows
            .iter()
            .position(|vr| vr.node_id == editing_nid)
        {
            Some(i) => i,
            None => return,
        };

        let editing_column = core.editing_column;
        let value_column_ids: Vec<_> = core.value_column_ids.clone();
        let slots: Vec<_> = core.hts.column_layout().body_slots().collect();
        let row_height = core.hts.row_height();
        drop(core);

        let vid = match value_column_ids.get(editing_column) {
            Some(v) => *v,
            None => return,
        };
        let slot = match slots.iter().find(|s| s.column_id == vid) {
            Some(s) => *s,
            None => return,
        };

        let theme = &cx.theme;
        let font_size = theme.typography.font_size;
        let sf = cx.scene.scale_factor();

        let base_x = rect.x;
        let snapped_y = snap_to_physical(rect.y, sf);
        let row_y = snapped_y + (self.first_sorted + vi) as f32 * row_height;
        let cell_x = base_x + slot.x;

        let error_font_size = font_size - 1.0;
        let error_run = cx.text_engine.shape(&error, error_font_size);

        // Tooltip geometry.
        let pad_x: f32 = 6.0;
        let pad_y: f32 = 3.0;
        let radius: f32 = 4.0;
        let tooltip_x = cell_x;
        let tooltip_y = row_y + row_height + 1.0;
        let tooltip_w = error_run.width + pad_x * 2.0;
        let tooltip_h = error_run.height + pad_y * 2.0;
        let tooltip_rect = RectF::new(tooltip_x, tooltip_y, tooltip_w, tooltip_h);

        // Rounded background + border (SDF rect pipeline — works in overlay pass).
        let border_color = crate::core::paint::Color {
            a: 0.40,
            ..theme.colors.semantic.error
        };
        // Border outline (overlay rect pass — outline only, transparent fill,
        // does not occlude text).
        cx.scene.push_border_rounded_rect(
            tooltip_rect,
            border_color,
            1.0,
            RoundedCorners::uniform(radius),
            LAYER_OVERLAY + 1,
            None,
        );

        // Error text with fill background as TextBackgroundSpan.
        // TextBackgroundSpan renders in the text pass BEFORE glyphs,
        // so the fill doesn't cover the error text.
        // Same pattern as ComboBox popup (POPUP_TEXT_LAYER).
        let text_x = tooltip_x + pad_x;
        let text_y = tooltip_y + pad_y;
        cx.scene.push_text_with_backgrounds(
            &error_run,
            text_x,
            text_y,
            theme.colors.semantic.error,
            vec![TextBackgroundSpan {
                x_offset: -pad_x,
                y_offset: -pad_y,
                width: tooltip_w,
                height: tooltip_h,
                color: theme.colors.surfaces.level3,
            }],
            LAYER_OVERLAY + 2,
            None,
        );
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase == EventPhase::Capture {
            return false;
        }

        // Bubble phase: unchanged (Enter/Escape from TextField children).
        if phase == EventPhase::Bubble {
            return false;
        }

        if phase != EventPhase::Target {
            return false;
        }

        let Event::Pointer(pe) = event else {
            return false;
        };

        match pe.kind {
            PointerEventKind::Down => {
                if pe.button != Some(PointerButton::Primary) {
                    return false;
                }
                let Some(rect) = cx.widget_global_rect() else {
                    return false;
                };
                let local_x = pe.global_pos.0 - rect.x;
                let local_y = pe.global_pos.1 - rect.y;

                if self.is_on_separator(local_x) {
                    return false;
                }

                let Some(vi) = self.hit_test_row(local_y) else {
                    return false;
                };

                let node_id = self.visible_rows[vi].node_id;

                // If editing is active and user clicks a different row → cancel.
                if let Some(editing_nid) = self.editing_node_id {
                    if node_id != editing_nid {
                        self.editing_node_id = None;
                        self.editing_original_text = None;
                        {
                            let mut core = self.core.borrow_mut();
                            core.editing_node_id = None;
                            core.editing_column = 0;
                        }
                        cx.invalidate_layout();
                    }
                }

                // Disclosure hit → toggle expansion.
                if self.core.borrow().tree_chrome.disclosure_click_enabled
                    && self.is_on_disclosure(local_x, vi)
                {
                    self.core.borrow_mut().hts.toggle_by_id(node_id);
                    cx.invalidate_layout();
                    return true;
                }

                // Otherwise focus the row.
                self.core.borrow_mut().focused_node_id = Some(node_id);
                cx.invalidate_layout();
                true
            }
            PointerEventKind::DoubleClick => {
                if pe.button != Some(PointerButton::Primary) {
                    return false;
                }
                let Some(rect) = cx.widget_global_rect() else {
                    return false;
                };
                let local_x = pe.global_pos.0 - rect.x;
                let local_y = pe.global_pos.1 - rect.y;
                if self.is_on_separator(local_x) {
                    return false;
                }
                let Some(vi) = self.hit_test_row(local_y) else {
                    return false;
                };
                let vr = &self.visible_rows[vi];
                let node_id = vr.node_id;

                // Sections / groups: toggle expand/collapse.
                if vr.has_children {
                    self.core.borrow_mut().hts.toggle_by_id(node_id);
                    cx.invalidate_layout();
                    return true;
                }

                // Editable leaf rows: activate edit mode.
                let should_activate = {
                    let core = self.core.borrow();
                    core.nodes.get(&node_id).map_or(false, |p| {
                        p.editable
                            && !matches!(
                                p.value,
                                PropertyValue::Section | PropertyValue::ReadOnly(_)
                            )
                    })
                };
                if should_activate {
                    // Clear keybind capture from any previous editing session.
                    self.core.borrow_mut().keybind_capture = false;

                    // Determine which value column was clicked (column index).
                    let clicked_column = {
                        let core = self.core.borrow();
                        let value_ids = core.value_column_ids.clone();
                        let layout_opt = core.hts.try_column_layout();
                        let mut col = 0usize;
                        if let Some(layout) = layout_opt {
                            let slots: Vec<_> = layout.body_slots().collect();
                            for (i, vid) in value_ids.iter().enumerate() {
                                if let Some(slot) = slots.iter().find(|s| s.column_id == *vid) {
                                    if local_x >= slot.x && local_x < slot.x + slot.width {
                                        col = i;
                                        break;
                                    }
                                }
                            }
                        }
                        col
                    };

                    let original = self
                        .core
                        .borrow()
                        .nodes
                        .get(&node_id)
                        .map(|n| n.value.display_text());
                    self.editing_node_id = Some(node_id);
                    self.editing_original_text = original;
                    {
                        let mut core = self.core.borrow_mut();
                        core.editing_node_id = Some(node_id);
                        core.cancel_node_id = Some(node_id);
                        core.editing_column = clicked_column;
                    }
                    // Check if this is a KeyBinding — enter capture mode.
                    {
                        let core = self.core.borrow();
                        if let Some(prop) = core.nodes.get(&node_id) {
                            if matches!(prop.value, PropertyValue::KeyBinding(_)) {
                                drop(core);
                                self.core.borrow_mut().keybind_capture = true;
                            }
                        }
                    }
                    cx.invalidate_layout();
                    return true;
                }

                false
            }
            _ => false,
        }
    }

    fn sync_scroll(&mut self, scroll_y: f32) -> bool {
        let mut core = self.core.borrow_mut();
        let prev = core.hts.scroll_offset();
        if (scroll_y - prev).abs() < 0.01 {
            return false;
        }
        core.hts.scroll_to(scroll_y);
        true
    }

    fn take_requested_scroll_y(&mut self) -> Option<f32> {
        self.core.borrow_mut().requested_scroll_y.take()
    }

    fn separator_hit_bands(&self) -> Option<Vec<f32>> {
        let core = self.core.borrow();
        let layout = core.hts.try_column_layout()?;
        let slots: Vec<_> = layout.header_slots().collect();
        if slots.len() <= 1 {
            return Some(Vec::new());
        }
        Some(
            slots[..slots.len() - 1]
                .iter()
                .map(|slot| slot.x + slot.width - 1.0)
                .collect(),
        )
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn needs_viewport_constraint(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "PropertyEditorBody"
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
