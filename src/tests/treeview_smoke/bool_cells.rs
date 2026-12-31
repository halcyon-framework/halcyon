//! Routed resident controls share the native TreeView, CMS and source owners.

use super::*;
use crate::{
    core::{event::UiInteractionPolicy, math::Point},
    engines::cell_source::{Cell, CellSource, PermissionAction, PermissionQuery, PermissionResult, PropertyValue},
    widgets::{checkbox::Checkbox, disclosure_toggle::DisclosureToggle, tabular_view::column::ColumnId},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(Default)]
struct Values {
    values:            HashMap<u64, bool>,
    denied:            bool,
    read_only:         bool,
    missing:           bool,
    reject_validation: bool,
    reject_commit:     bool,
    validations:       usize,
    commits:           Vec<(u64, bool)>,
    permits:           Vec<usize>,
    reads:             usize,
}

struct Source {
    values:    Rc<RefCell<Values>>,
    check:     ColumnId,
    read_only: ColumnId,
}

impl CellSource for Source {
    fn cell(&self, row: u64, column: ColumnId) -> Option<Cell> {
        let mut state = self.values.borrow_mut();
        state.reads += 1;
        if state.missing {
            return None;
        }
        Some(Cell::new(PropertyValue::Bool(*state.values.get(&row).unwrap_or(&false)), column != self.read_only && !state.read_only))
    }

    fn commit_cell(&mut self, row: u64, column: ColumnId, value: PropertyValue) -> bool {
        assert_eq!(column, self.check);
        let PropertyValue::Bool(value) = value else { panic!("a typed Bool proposal") };
        let mut state = self.values.borrow_mut();
        state.commits.push((row, value));
        if state.reject_commit {
            return false;
        }
        state.values.insert(row, value);
        true
    }

    fn validate(&self, _: u64, _: ColumnId, _: &PropertyValue) -> Result<(), String> {
        let mut state = self.values.borrow_mut();
        state.validations += 1;
        if state.reject_validation { Err("refused".into()) } else { Ok(()) }
    }

    fn permission_check(&self, query: PermissionQuery) -> PermissionResult {
        let mut state = self.values.borrow_mut();
        if matches!(query.action, PermissionAction::Edit) {
            state.permits.push(query.column_index.expect("body-slot ordinal"));
        }
        if state.denied { PermissionResult::Deny } else { PermissionResult::Permit }
    }

    fn revision(&self) -> u64 {
        self.values.borrow().commits.len() as u64
    }
}

fn fixture(many: bool) -> (TreeActivationFixture, Rc<RefCell<Values>>, ColumnId, ColumnId, Rc<RefCell<dyn CellSource>>) {
    let values = Rc::new(RefCell::new(Values::default()));
    let mut view = TreeView::new();
    let mut columns = ColumnModel::new();
    let mut hidden = Column::new(30.0);
    hidden.visible = false;
    let check = Column::new(34.0);
    let check_id = check.id;
    let name = Column::new(220.0);
    let name_id = name.id;
    let read_only = Column::new(40.0);
    let read_only_id = read_only.id;
    for column in [hidden, check, name, read_only] {
        columns.push(column);
    }
    view.set_columns(columns);
    view.set_tree_column(name_id);
    view.set_tree_data(if many {
        (0..40)
            .map(|id| NodeMeta {
                node_id:      id,
                parent_index: None,
                depth:        0,
                label:        format!("Leaf {id}"),
                has_children: false,
            })
            .collect()
    } else {
        build_simple_tree()
    });
    let source: Rc<RefCell<dyn CellSource>> = Rc::new(RefCell::new(Source {
        values:    values.clone(),
        check:     check_id,
        read_only: read_only_id,
    }));
    view.set_cell_source(Some(source.clone()));
    (TreeActivationFixture::with_view(UiInteractionPolicy::NavigationAndCapture, true, view, ScrollArea::new_unwired()), values, check_id, read_only_id, source)
}

fn check(f: &TreeActivationFixture, row: u64) -> NodeId {
    let body = f
        .tree
        .node(f.body)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<crate::widgets::tree_view::TreeViewBody>()
        .unwrap();
    let y = body.test_realized_row_probe_entries().into_iter().find(|r| r.row_id == row).unwrap().rect.y;
    f.tree
        .children(f.body)
        .into_iter()
        .find(|&node| {
            f.tree.node(node).unwrap().widget.as_any().is::<Checkbox>()
                && f.tree.node(node).unwrap().cell_editor_presentation == crate::core::appearance::CellEditorPresentation::CellIntegrated
                && f.tree.get_rect(node).unwrap().y == y
        })
        .expect("actual factory Checkbox at this row's viewport allocation")
}

fn click_check(f: &mut TreeActivationFixture, row: u64) {
    let node = check(f, row);
    let point = f.tree.get_absolute_paint_rect(node).unwrap().center();
    f.button(point, true);
    f.button(point, false);
}

fn checked(f: &TreeActivationFixture, node: NodeId) -> bool {
    f.tree.node(node).unwrap().widget.as_any().downcast_ref::<Checkbox>().unwrap().is_checked()
}

fn authored_width(f: &mut TreeActivationFixture, column: ColumnId, width: f32) {
    // User-resize setters floor widths at 32. The raw column model admits the
    // narrower authored allocation without changing that independent policy.
    let columns: Vec<_> = f.view().hts_handle().borrow().column_model().columns().iter().cloned().collect();
    let mut model = ColumnModel::new();
    for mut item in columns {
        if item.id == column {
            item.preferred_width = width;
        }
        model.push(item);
    }
    f.view_mut().set_columns(model);
    f.tree.mark_layout_dirty(f.tree_node);
}

#[test]
fn hal391_tree_bool_primary_toggles_once_without_leaf_or_disclosure_and_keeps_cue() {
    let (mut f, values, _, _, _) = fixture(false);
    let child = check(&f, 1);
    assert_eq!(
        f.tree
            .children(f.body)
            .iter()
            .filter(|&&id| f.tree.node(id).unwrap().widget.as_any().is::<Checkbox>()
                && f.tree.node(id).unwrap().cell_editor_presentation == crate::core::appearance::CellEditorPresentation::CellIntegrated)
            .count(),
        3,
        "no resident over the tree or read-only Bool columns"
    );
    assert_eq!(f.tree.node(child).unwrap().cell_editor_presentation, crate::core::appearance::CellEditorPresentation::CellIntegrated);
    let rect = f.tree.get_rect(child).unwrap();
    assert_eq!((rect.x, rect.width, rect.height), (0.0, 33.0, 24.0));
    click_check(&mut f, 1);
    assert!(values.borrow().commits.is_empty(), "routing only publishes the original proposal");
    f.frame();
    assert_eq!(values.borrow().commits, [(1, true)]);
    assert_eq!(values.borrow().validations, 1);
    assert!(values.borrow().permits.iter().all(|&ordinal| ordinal == 0), "hidden model column is not an edit ordinal");
    assert!(checked(&f, child));
    assert!(f.pending.borrow().is_empty());
    assert_eq!(f.view().hts_handle().borrow_mut().visible_rows().len(), 3);

    f.click(1);
    assert_eq!(*f.pending.borrow(), [1], "the adjacent leaf keeps its own activation");
    f.pending.borrow_mut().clear();
    let disclosure = f
        .tree
        .children(f.body)
        .into_iter()
        .find(|&id| f.tree.node(id).unwrap().widget.as_any().is::<DisclosureToggle>())
        .unwrap();
    let point = f.tree.get_absolute_paint_rect(disclosure).unwrap().center();
    f.button(point, true);
    f.button(point, false);
    f.frame();
    assert_eq!(f.view().hts_handle().borrow_mut().visible_rows().len(), 1);
    assert!(f.pending.borrow().is_empty());
}

#[test]
fn hal391_tree_bool_refused_disabled_and_replaced_source_never_publish_a_success() {
    let (mut f, values, column, read_only, source) = fixture(false);
    let child = check(&f, 1);
    let identity = f.owner(child);
    f.view_mut().set_cell_source(Some(source));
    f.frame();
    assert_eq!(f.owner(check(&f, 1)), identity, "the same source allocation keeps its installation");
    values.borrow_mut().reject_validation = true;
    click_check(&mut f, 1);
    f.frame();
    assert!(values.borrow().commits.is_empty());
    assert!(!checked(&f, child), "refusal resynchronizes the retained Checkbox");
    values.borrow_mut().reject_validation = false;
    values.borrow_mut().reject_commit = true;
    click_check(&mut f, 1);
    f.frame();
    assert_eq!(values.borrow().commits, [(1, true)]);
    assert!(!checked(&f, child), "a refused commit is not a successful value change");
    values.borrow_mut().commits.clear();
    values.borrow_mut().reject_commit = false;
    values.borrow_mut().denied = true;
    f.view_mut().refresh_visible_cells();
    f.frame();
    assert_eq!(f.owner(check(&f, 1)), identity);
    assert!(f.tree.node(child).unwrap().widget.as_any().downcast_ref::<Checkbox>().unwrap().is_disabled());
    click_check(&mut f, 1);
    f.frame();
    assert!(values.borrow().commits.is_empty());
    assert!(f.pending.borrow().is_empty(), "disabled controls cannot fall through to a leaf");

    values.borrow_mut().denied = false;
    f.view_mut().refresh_visible_cells();
    f.frame();
    click_check(&mut f, 1);
    let replacement = Rc::new(RefCell::new(Values::default()));
    f.view_mut().set_cell_source(Some(Rc::new(RefCell::new(Source {
        values: replacement.clone(),
        check: column,
        read_only,
    }))));
    f.frame();
    assert!(values.borrow().commits.is_empty());
    assert!(replacement.borrow().commits.is_empty(), "a reused row number cannot inherit the old proposal");
    assert_ne!(f.owner(check(&f, 1)), identity);
}

#[test]
fn hal391_tree_bool_retains_visible_mounts_at_fractional_scroll_and_palette_and_retires_empty_narrow() {
    let (mut f, values, column, _, _) = fixture(true);
    let child = check(&f, 2);
    let identity = f.owner(child);
    let scroll = f.tree.parent(f.body).unwrap();
    f.tree
        .node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .scroll_to_y(25.5);
    {
        let _update = crate::core::rect_authority::UpdateAuthorityGuard::enter();
        f.tree.update_scroll_animations(1.0);
    }
    f.frame();
    assert_eq!(f.owner(check(&f, 2)), identity);
    let rect = f.tree.get_rect(child).unwrap();
    let presented = f.view().hts_handle().borrow().scroll_offset();
    assert!(presented > 0.0 && presented.fract() != 0.0);
    assert_eq!(rect.y, (48.0 - presented) as f32, "row two follows the actual smooth viewport, not its target or content-space Y");
    click_check(&mut f, 2);
    f.frame();
    assert_eq!(values.borrow().commits, [(2, true)]);
    for theme in [Theme::light(), Theme::dark()] {
        f.retained.frame_with_appearance(
            &mut f.tree,
            f.root,
            Constraints::tight(Size::new(320.0, 200.0)),
            &theme,
            &mut f.text,
            &crate::core::icon::IconRegistry::new(&[]),
            &f.domains,
            crate::core::event::WindowId::PRIMARY,
        );
        assert_eq!(f.owner(check(&f, 2)), identity);
        assert_eq!(f.tree.get_rect(child).unwrap(), rect);
        assert!(checked(&f, child));
    }

    f.frame();
    let reads = values.borrow().reads;
    f.frame();
    assert_eq!(values.borrow().reads, reads, "settled paint/update does not poll the provider");
    authored_width(&mut f, column, 8.0);
    f.frame();
    assert!(
        !f.tree
            .children(f.body)
            .iter()
            .any(|&id| f.tree.node(id).unwrap().widget.as_any().is::<Checkbox>()
                && f.tree.node(id).unwrap().cell_editor_presentation == crate::core::appearance::CellEditorPresentation::CellIntegrated)
    );
    authored_width(&mut f, column, 34.0);
    f.frame();
    assert_ne!(f.owner(check(&f, 2)), identity);
    f.view_mut().set_tree_data(Vec::new());
    f.tree.mark_layout_dirty(f.tree_node);
    f.frame();
    assert!(
        !f.tree
            .children(f.body)
            .iter()
            .any(|&id| f.tree.node(id).unwrap().widget.as_any().is::<Checkbox>()
                && f.tree.node(id).unwrap().cell_editor_presentation == crate::core::appearance::CellEditorPresentation::CellIntegrated)
    );
}

#[test]
fn hal391_tree_bool_current_role_and_membership_qualify_pending_delivery() {
    let (mut f, values, column, _, _) = fixture(false);
    click_check(&mut f, 1);
    values.borrow_mut().read_only = true;
    f.view_mut().refresh_visible_cells();
    f.frame();
    assert!(values.borrow().commits.is_empty());
    assert!(
        !f.tree
            .children(f.body)
            .iter()
            .any(|&id| f.tree.node(id).unwrap().widget.as_any().is::<Checkbox>()
                && f.tree.node(id).unwrap().cell_editor_presentation == crate::core::appearance::CellEditorPresentation::CellIntegrated)
    );
    values.borrow_mut().read_only = false;
    f.view_mut().refresh_visible_cells();
    f.frame();
    click_check(&mut f, 1);
    authored_width(&mut f, column, 8.0);
    f.frame();
    assert!(values.borrow().commits.is_empty(), "a pending proposal cannot use a collapsed allocation");
    authored_width(&mut f, column, 34.0);
    f.frame();
    click_check(&mut f, 1);
    f.view_mut().set_tree_data(vec![build_simple_tree()[0].clone()]);
    f.tree.mark_layout_dirty(f.tree_node);
    f.frame();
    assert!(values.borrow().commits.is_empty());
    values.borrow_mut().missing = true;
    f.view_mut().refresh_visible_cells();
    f.frame();
    assert!(
        !f.tree
            .children(f.body)
            .iter()
            .any(|&id| f.tree.node(id).unwrap().widget.as_any().is::<Checkbox>()
                && f.tree.node(id).unwrap().cell_editor_presentation == crate::core::appearance::CellEditorPresentation::CellIntegrated)
    );
}
