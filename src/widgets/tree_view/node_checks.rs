//! Stable node membership and bounded, ordinary Checkbox children.

use super::body::{TREE_CONTROL_WIDTH, TreeViewCore};
use crate::{
    core::{
        layout::Constraints,
        math::{RectF, Size},
        widget::LayoutContext,
        widget_tree::{WidgetHandle, WidgetKey},
    },
    engines::{hierarchical::VisibleRow, row_topology::TopologyEngine},
    widgets::{checkbox::Checkbox, tabular_view::column::ColumnId},
};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap, HashSet},
    rc::{Rc, Weak},
};

pub(super) struct NodeChecks {
    pub visible:         bool,
    pub checked:         BTreeSet<u64>,
    pub callback:        Option<Box<dyn FnMut(u64, bool)>>,
    pub dirty:           bool,
    pub geometry_dirty:  bool,
    pub size:            f32,
    // Sorted generations advance later than replacement. While dirty, the
    // immediate HTS revision distinguishes pending replacements as well.
    membership_revision: Option<(u64, Option<u64>)>,
}

impl Default for NodeChecks {
    fn default() -> Self {
        Self {
            visible:             true,
            checked:             BTreeSet::new(),
            callback:            None,
            dirty:               false,
            geometry_dirty:      false,
            size:                0.0,
            membership_revision: None,
        }
    }
}

impl TreeViewCore {
    pub(super) fn reconcile_node_checks(&mut self) {
        let hts = self.cms.hts();
        let revision = (hts.topology().topology_version(), hts.topology().is_topology_dirty().then(|| hts.revision()));

        // The same sorted/pending replacement revision needs no membership scan.
        if self.node_checks.membership_revision == Some(revision) {
            return;
        }

        let previous = self.node_checks.checked.len();
        self.node_checks.checked.retain(|id| hts.topology().index_for_id(*id).is_some());
        self.node_checks.dirty |= previous != self.node_checks.checked.len();
        self.node_checks.membership_revision = Some(revision);
    }

    /// The same lane decision serves header, autosize and actual body allocation.
    pub(super) fn node_check_inset(&self, slot_width: f32) -> f32 {
        let size = self.node_checks.size;
        let lane = size + 12.0;
        let root_disclosure_right = lane + (self.indent_step - TREE_CONTROL_WIDTH) * 0.5 + TREE_CONTROL_WIDTH;
        if self.node_checks.visible && size > 0.0 && self.cms.hts().row_height() >= size && slot_width - 1.0 >= root_disclosure_right {
            lane
        } else {
            0.0
        }
    }
}

struct CheckLease {
    topology:      Cell<u64>,
    geometry:      Cell<(f32, f32, f32)>,
    configuration: Cell<u64>,
    scroll_y:      Cell<f64>,
    column:        Cell<ColumnId>,
}

pub(super) struct NodeCheckMount {
    handle: WidgetHandle<Checkbox>,
    lease:  Rc<CheckLease>,
}

fn emit(core: &Weak<RefCell<TreeViewCore>>, lease: &Weak<CheckLease>, id: u64, checked: bool) {
    // Delivery belongs only to a still-live core and realized control lease.
    let (Some(core), Some(lease)) = (core.upgrade(), lease.upgrade()) else {
        return;
    };

    let callback = {
        let mut core = core.borrow_mut();
        core.reconcile_node_checks();

        // A reused control must still match its role, identity and allocation lease.
        let admitted = {
            let hts = core.cms.hts();
            core.node_checks.visible
                && !hts.topology().is_topology_dirty()
                && core.tree_column_id == Some(lease.column.get())
                && core.layout_configuration == lease.configuration.get()
                && hts.topology().topology_version() == lease.topology.get()
                && hts.topology().index_for_id(id).is_some()
                && hts.scroll_offset() == lease.scroll_y.get()
                && hts.try_column_layout().is_some_and(|layout| {
                    layout
                        .body_slots()
                        .find(|slot| slot.column_id == lease.column.get())
                        .is_some_and(|slot| core.node_check_inset(slot.width) > 0.0 && (slot.x, slot.width, hts.row_height()) == lease.geometry.get())
                })
        };

        if !admitted {
            core.node_checks.dirty = true;
            return;
        }

        let changed = if checked { core.node_checks.checked.insert(id) } else { core.node_checks.checked.remove(&id) };

        // An equal mark must not repeat a user notification.
        if !changed {
            return;
        }

        core.node_checks.dirty = true;
        core.node_checks.callback.take()
    };

    // Release the core borrow before user code; retain any callback replacement it supplies.
    if let Some(mut callback) = callback {
        callback(id, checked);
        core.borrow_mut().node_checks.callback.get_or_insert(callback);
    }
}

pub(super) fn reconcile_children(
    core: &Rc<RefCell<TreeViewCore>>,
    mounted: &mut HashMap<u64, NodeCheckMount>,
    cx: &mut LayoutContext,
    visible: &[VisibleRow],
    first_sorted: usize,
    admitted_window: bool,
) {
    // A provisional offer cannot retire or synchronize a nonempty resident
    // window. Confirmed empty membership may still retire its old controls.
    if !admitted_window && core.borrow().cms.hts().topology().is_tree_active() {
        return;
    }

    // Collect owned window work under the core borrow, before mutating the widget tree.
    let (slot, size, row_height, scroll_y, topology, configuration, work) = {
        let mut core = core.borrow_mut();
        core.reconcile_node_checks();
        let hts = core.cms.hts();
        let slot = core
            .tree_column_id
            .and_then(|id| {
                hts.column_layout()
                    .body_slots()
                    .find(|slot| slot.column_id == id)
                    .map(|slot| (id, slot.x, slot.width))
            })
            .filter(|(_, _, width)| admitted_window && core.node_check_inset(*width) > 0.0);

        let work: Vec<_> = if slot.is_some() {
            visible
                .iter()
                .map(|row| (row.node_id, core.node_checks.checked.contains(&row.node_id)))
                .collect()
        } else {
            Vec::new()
        };

        (slot, core.node_checks.size, hts.row_height(), hts.scroll_offset(), hts.topology().topology_version(), core.layout_configuration, work)
    };

    let parent = cx.current_node().expect("TreeViewBody check parent");
    let eligible: HashSet<_> = work.iter().map(|(id, _)| *id).collect();
    let stale: Vec<_> = mounted.keys().copied().filter(|id| !eligible.contains(id)).collect();

    for id in stale {
        if let Some(old) = mounted.remove(&id) {
            // A valid node owned elsewhere is not ours to delete.
            if let Ok(node) = cx.tree.resolve_widget(&old.handle)
                && cx.tree.parent(node) == Some(parent)
            {
                cx.tree.remove_node(node);
            }
        }
    }

    // Retirement is complete even when this offer has no admitted check lane.
    let Some((column, x, slot_width)) = slot else {
        core.borrow_mut().node_checks.dirty = false;
        return;
    };

    for (index, (id, checked)) in work.into_iter().enumerate() {
        // Forget an invalid or reparented binding before considering a local mount.
        if mounted
            .get(&id)
            .is_some_and(|old| cx.tree.resolve_widget(&old.handle).map_or(true, |node| cx.tree.parent(node) != Some(parent)))
        {
            mounted.remove(&id);
        }

        // Only a missing local binding needs a new Checkbox and lease.
        if !mounted.contains_key(&id) {
            let lease = Rc::new(CheckLease {
                topology:      Cell::new(topology),
                geometry:      Cell::new((x, slot_width, row_height)),
                configuration: Cell::new(configuration),
                scroll_y:      Cell::new(scroll_y),
                column:        Cell::new(column),
            });
            let owner = Rc::downgrade(core);
            let binding = Rc::downgrade(&lease);
            let checkbox = Checkbox::checked(checked).on_toggle_changed(move |checked| emit(&owner, &binding, id, checked));

            let node = cx
                .tree
                .add_child(parent, Box::new(checkbox), Some(WidgetKey::String(format!("tree-node-check:{id}"))), 0);
            let handle = cx.tree.widget_handle::<Checkbox>(node).expect("ordinary tree Checkbox");
            mounted.insert(id, NodeCheckMount { handle, lease });
        }

        // Refresh the retained control's lease from the current allocation.
        let current = &mounted[&id];
        current.lease.topology.set(topology);
        current.lease.geometry.set((x, slot_width, row_height));
        current.lease.configuration.set(configuration);
        current.lease.scroll_y.set(scroll_y);
        current.lease.column.set(column);

        let node = cx.tree.resolve_widget(&current.handle).expect("current tree Checkbox mount");
        let checkbox = cx
            .tree
            .node_mut(node)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<Checkbox>()
            .expect("tree Checkbox identity");

        // An unchanged silent mirror leaves the control's current animation alone.
        if checkbox.is_checked() != checked {
            checkbox.set_checked(checked);
            cx.tree.mark_paint_dirty(node);
        }

        // Keep Y in f64 until the final cast to preserve scroll precision in this calculation.
        cx.layout_child(node, Constraints::tight(Size::new(size, row_height)));
        let y = ((first_sorted + index) as f64 * row_height as f64 - scroll_y) as f32;
        cx.set_child_rect(node, RectF::new(x + 6.0, y, size, row_height));
    }

    core.borrow_mut().node_checks.dirty = false;
}
