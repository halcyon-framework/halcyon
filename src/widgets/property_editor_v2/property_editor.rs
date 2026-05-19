// =============================================================================
// SPEC-HAL-260A §4.1 / §8.2: PropertyEditor (outer composite)
// =============================================================================
//
// Outer widget for PE v2. Owns `PropertyEditorCore` via `Rc<RefCell<...>>`
// (§8.3), composes the body inside a ScrollArea (typically wrapped by the
// consumer or a future I-phase helper), and (in subsequent O-phase tasks)
// will paint the header, route keyboard events, and handle column resize.
// Mirrors `TreeView`'s structural pattern.
//
// O1 scope: skeleton — constructor with default Name + Value columns,
// `create_body_widget`, minimal Widget impl that resolves column geometry
// once at composite level and positions a single body child below a
// reserved header strip. Header paint, keyboard handling, column resize,
// and any filter/footer come in O2/O3/O4.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::ordered_selection::{OrderedSelectionState, SelectionMode};
use crate::core::scroll_container::HorizontalScrollLink;
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::engines::hierarchical::HierarchicalTabularSubstrate;
use crate::model::tabular::column::{Column, ColumnModel};
use crate::utils::id::WidgetInternalId;

use super::body::PropertyEditorBody;
use super::core::PropertyEditorCore;
use super::policy::PropertyEditorPolicy;
use super::types::ColumnKind;

/// Default row height for PE rows (pixels). Matches the old PE baseline.
const DEFAULT_ROW_HEIGHT: f32 = 24.0;

/// Reserved height for the header strip (pixels). O2 paints the header
/// background, column titles, and column separators into this region.
const DEFAULT_HEADER_HEIGHT: f32 = 24.0;

/// SPEC-HAL-260A §4.1: outer composite widget. Owns the shared
/// `PropertyEditorCore` and composes the body below a reserved header
/// strip.
///
/// Mirrors `TreeView`'s structural pattern: the outer holds the core,
/// `PropertyEditorBody` is a separate widget added as a child (typically
/// inside a `ScrollArea` between this PE and the body, set up by the
/// consumer).
pub struct PropertyEditor {
    id: WidgetInternalId,
    core: Rc<RefCell<PropertyEditorCore>>,
    /// Reserved height for the header strip. O2 paints into this region.
    header_height: f32,
}

impl PropertyEditor {
    /// Create a new PropertyEditor with default Name + Value columns.
    ///
    /// Defaults match the SPEC-HAL-260 baseline (carried into v2):
    /// - **Name** column: `ColumnKind::NonData`; also serves as the tree
    ///   column (hosts disclosure toggles). 200px preferred, 100px min.
    /// - **Value** column: `ColumnKind::Data`. 200px preferred, 80px min,
    ///   flex 1.
    ///
    /// Consumers can replace columns later via a `set_columns` API
    /// (Phase O; not yet implemented). The default covers the common
    /// two-column property-editor shape until then.
    pub fn new() -> Self {
        let mut hts = HierarchicalTabularSubstrate::new();
        hts.set_row_height(DEFAULT_ROW_HEIGHT);

        let name_col = Column::new(200.0).with_min_width(100.0);
        let value_col = Column::new(200.0).with_min_width(80.0).with_flex(1.0);
        let name_column_id = name_col.id;
        let value_column_id = value_col.id;

        let mut model = ColumnModel::new();
        model.push(name_col);
        model.push(value_col);
        hts.set_columns(model);

        let mut column_kinds = HashMap::new();
        column_kinds.insert(name_column_id, ColumnKind::NonData);
        column_kinds.insert(value_column_id, ColumnKind::Data);

        let mut column_titles = HashMap::new();
        column_titles.insert(name_column_id, "Name".to_string());
        column_titles.insert(value_column_id, "Value".to_string());

        Self {
            id: WidgetInternalId::new(),
            core: Rc::new(RefCell::new(PropertyEditorCore {
                // --- Topology + geometry ---
                hts,
                column_kinds,
                name_column_id,
                tree_column_id: name_column_id,
                value_column_ids: vec![value_column_id],
                column_titles,
                column_readonly: HashSet::new(),

                // --- Property data ---
                data_source: None,
                property_nodes: HashMap::new(),
                data_revision: 0,

                // --- Row-axis selection / focus ---
                selection: OrderedSelectionState::new(SelectionMode::Multi),

                // --- Column-axis focus ---
                focused_column: None,
                last_data_column: None,

                // --- Edit state ---
                edit_session: None,

                // --- Drag selection ---
                selection_drag_anchor: None,
                selection_drag_active: false,
                selection_drag_did_extend: false,

                // --- Column resize ---
                hovered_separator: None,
                active_resize_separator: None,

                // --- Hover (cell-level) ---
                hovered_cell: None,

                // --- Body ↔ outer signaling ---
                body_widget_id: None,
                requested_scroll_y: None,
                focused: false,
                scale_factor: 1.0,
                horizontal_scroll_link: Some(HorizontalScrollLink::new()),

                // --- Interaction policy ---
                policy: PropertyEditorPolicy::default(),

                // --- Validation feedback ---
                validation_error: None,
            })),
            header_height: DEFAULT_HEADER_HEIGHT,
        }
    }

    /// Create the body content widget (`PropertyEditorBody`).
    ///
    /// Call this before adding PE to the widget tree. Add the returned
    /// body as the content of a `ScrollArea`, then add the `ScrollArea`
    /// as a child of this PropertyEditor. Mirrors
    /// `TreeView::create_body_widget`.
    pub fn create_body_widget(&self) -> PropertyEditorBody {
        PropertyEditorBody::new(self.core.clone())
    }
}

impl Default for PropertyEditor {
    fn default() -> Self {
        Self::new()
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
        let body_h = (h - header_h).max(0.0);

        // Resolve column geometry once at composite level — before any
        // child layout. Body is a pure consumer of resolved geometry
        // (mirrors TreeView at tree_view.rs:805).
        let sf = self.core.borrow().scale_factor;
        self.core.borrow_mut().hts.resolve_geometry(w, sf);

        // O1: single child — typically the consumer-wrapped
        // ScrollArea+Body. O2 will add a header sibling (Outer-painted)
        // and possibly a footer below.
        if !children.is_empty() {
            let c = Constraints::new(w, w, body_h, body_h);
            cx.layout_child(children[0], c);
            cx.set_child_rect(children[0], RectF::new(0.0, header_h, w, body_h));
        }

        let size = Size::new(w, h);
        LayoutResult::new(size, size)
    }

    fn paint(
        &self,
        _cx: &mut PaintContext,
        _rect: RectF,
        _children: &[crate::core::widget_tree::NodeId],
    ) {
        // O2 fills the header paint (background, column titles, column
        // separators). Body and other children paint themselves via the
        // framework's tree traversal.
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn focusable(&self) -> bool {
        // SPEC-HAL-260A §10: PE is a focus target. O3 will further
        // declare it as a focus scope (`defines_focus_scope`) for
        // contained Tab navigation.
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "PropertyEditor"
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
