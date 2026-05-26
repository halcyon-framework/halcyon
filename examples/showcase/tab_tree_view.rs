// Showcase — Tree View tab content.
//
// Standalone showcase of TreeView at scale. Loads a synthetic ~100,000-node
// datacenter fleet hierarchy into a single tree-column TreeView, exercising
// HierarchicalTabularSubstrate's virtualization at 20x the stress baseline
// established by examples/treeview.rs (5,000 nodes).
//
// Composition mirrors examples/treeview.rs:135-219, substituting `parent`
// (the showcase's content_node) for the standalone's root Flex column:
//
//   content_node (passed in by ShowcaseScreen::build)
//     +- TreeView (flex 1.0)
//          +- ScrollArea (horizontal scrollbar enabled, scroll-link wired)
//          |    +- TreeViewBody
//          +- TreeViewFooter
//
// TreeViewBody paints cell content for the tree column only — non-tree
// columns render as empty cells (src/widgets/tree_view/body.rs:648-650).
// This tab registers data columns anyway, mirroring examples/treeview.rs's
// stress demo (SPEC-HAL-259), so the showcase demonstrates the full
// TreeView column-structure surface: header titles, column separators,
// column-resize affordances, and horizontal scrolling with header-body
// scroll-link tracking. Visible data-cell content is out of scope for
// TreeView at this time (would require framework work in TreeViewBody).

use super::ShowcaseScreen;
use halcyon::core::app::ScreenFrameContext;
use halcyon::core::layout::FlexParams;
use halcyon::core::widget_tree::NodeId;
use halcyon::engines::hierarchical::NodeMeta;
use halcyon::prelude::*;
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::tabular_view::column::{Column, ColumnModel};
use halcyon::widgets::tree_view::TreeView;

// =============================================================================
// Synthetic datacenter fleet topology generator.
// =============================================================================
//
// Six-level hierarchy:
//
//   L0  Fleet (root)                                       1
//   L1  Region                                             4
//   L2  Datacenter                                        20
//   L3  Rack                                             500
//   L4  Host                                          10,000
//   L5  Service instance (leaf)                       90,000
//                                                ----------
//                                          Total:   100,525
//
// Labels are deterministic. Host serial is global (host-h00000 .. host-h09999);
// other levels number per parent. Service instance labels cycle through nine
// fixed service names per host.

const REGION_COUNT: usize = 4;
const DCS_PER_REGION: usize = 5;
const RACKS_PER_DC: usize = 25;
const HOSTS_PER_RACK: usize = 20;
const INSTANCES_PER_HOST: usize = 9;

const REGION_NAMES: [&str; REGION_COUNT] =
    ["us-east-1", "us-west-2", "eu-west-1", "ap-southeast-2"];

const SERVICE_NAMES: [&str; INSTANCES_PER_HOST] = [
    "api-gateway",
    "auth-service",
    "cache-redis",
    "ingest-pipeline",
    "metrics-collector",
    "scheduler",
    "storage-blob",
    "telemetry-emitter",
    "worker-pool",
];

const EXPECTED_NODE_COUNT: usize = 1
    + REGION_COUNT
    + REGION_COUNT * DCS_PER_REGION
    + REGION_COUNT * DCS_PER_REGION * RACKS_PER_DC
    + REGION_COUNT * DCS_PER_REGION * RACKS_PER_DC * HOSTS_PER_RACK
    + REGION_COUNT * DCS_PER_REGION * RACKS_PER_DC * HOSTS_PER_RACK * INSTANCES_PER_HOST;

/// Build the synthetic datacenter topology.
///
/// Returns a flat DFS-ordered `Vec<NodeMeta>` suitable for
/// `TreeView::set_tree_data`. Each node's `parent_index` points to an
/// earlier entry in the same Vec; the root sits at index 0.
fn build_dc_topology() -> Vec<NodeMeta> {
    let mut nodes: Vec<NodeMeta> = Vec::with_capacity(EXPECTED_NODE_COUNT);
    let mut host_serial: usize = 0;

    // L0: root
    let root_idx = nodes.len();
    nodes.push(NodeMeta {
        node_id: root_idx as u64,
        parent_index: None,
        depth: 0,
        has_children: true,
        label: "Fleet".to_string(),
    });

    for r in 0..REGION_COUNT {
        // L1: region
        let region_idx = nodes.len();
        nodes.push(NodeMeta {
            node_id: region_idx as u64,
            parent_index: Some(root_idx),
            depth: 1,
            has_children: true,
            label: REGION_NAMES[r].to_string(),
        });

        for dc in 0..DCS_PER_REGION {
            // L2: datacenter
            let dc_idx = nodes.len();
            nodes.push(NodeMeta {
                node_id: dc_idx as u64,
                parent_index: Some(region_idx),
                depth: 2,
                has_children: true,
                label: format!("{}-dc-{:02}", REGION_NAMES[r], dc + 1),
            });

            for rack in 0..RACKS_PER_DC {
                // L3: rack
                let rack_idx = nodes.len();
                nodes.push(NodeMeta {
                    node_id: rack_idx as u64,
                    parent_index: Some(dc_idx),
                    depth: 3,
                    has_children: true,
                    label: format!("rack-{:03}", rack + 1),
                });

                for _ in 0..HOSTS_PER_RACK {
                    // L4: host
                    let host_idx = nodes.len();
                    nodes.push(NodeMeta {
                        node_id: host_idx as u64,
                        parent_index: Some(rack_idx),
                        depth: 4,
                        has_children: true,
                        label: format!("host-h{:05}", host_serial),
                    });
                    host_serial += 1;

                    for inst in 0..INSTANCES_PER_HOST {
                        // L5: service instance (leaf)
                        let leaf_idx = nodes.len();
                        nodes.push(NodeMeta {
                            node_id: leaf_idx as u64,
                            parent_index: Some(host_idx),
                            depth: 5,
                            has_children: false,
                            label: SERVICE_NAMES[inst].to_string(),
                        });
                    }
                }
            }
        }
    }

    debug_assert_eq!(nodes.len(), EXPECTED_NODE_COUNT);
    nodes
}

impl ShowcaseScreen {
    /// Build the Tree View tab content.
    ///
    /// Mirrors examples/treeview.rs:135-219, with `parent` (the showcase's
    /// content_node) substituted for the standalone's root Flex column.
    /// Single tree column, no data columns — see file header for why.
    pub(super) fn build_tree_view(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let mut tree_view = TreeView::new();

        let nodes = build_dc_topology();
        tree_view.set_tree_data(nodes);

        // Tree column (400px) plus three data columns (300px each). Total
        // content width 1300px deliberately exceeds the showcase's tab
        // content area on typical windows, exercising the horizontal
        // scrollbar and the header↔body scroll link wired below. Data-
        // cell content is empty per the file-header note; the columns
        // exist to demonstrate header rendering, column separators, and
        // scroll behaviour. Column titles fit the datacenter fleet
        // topology that build_dc_topology produces.
        let mut col_model = ColumnModel::new();
        let tree_col = Column::new(400.0);
        let type_col = Column::new(300.0);
        let status_col = Column::new(300.0);
        let last_seen_col = Column::new(300.0);
        let tree_col_id = tree_col.id;
        let type_col_id = type_col.id;
        let status_col_id = status_col.id;
        let last_seen_col_id = last_seen_col.id;
        col_model.push(tree_col);
        col_model.push(type_col);
        col_model.push(status_col);
        col_model.push(last_seen_col);
        tree_view.set_columns(col_model);
        tree_view.set_tree_column(tree_col_id);
        tree_view.set_column_title(tree_col_id, "Name");
        tree_view.set_column_title(type_col_id, "Type");
        tree_view.set_column_title(status_col_id, "Status");
        tree_view.set_column_title(last_seen_col_id, "Last Seen");

        tree_view.set_footer_height(24.0);

        // Pull the horizontal scroll link before moving tree_view.
        let hscroll_link = tree_view.horizontal_scroll_link();

        // Body and footer share Rc state with TreeView — create both
        // before tree_view is moved into the widget tree.
        let body_widget = tree_view.create_body_widget();
        let footer_widget = tree_view.create_footer_widget();

        // TreeView fills the tab's content area.
        let tree_view_id = cx.tree.add_child(parent, Box::new(tree_view), None, 0);
        cx.tree.set_flex(tree_view_id, FlexParams::flexible(1.0));

        // ScrollArea is the first child of TreeView. Horizontal scrollbar
        // is enabled and the scroll link is wired so the (built-in) header
        // tracks body horizontal scroll.
        let scroll_area = ScrollArea::new_unwired()
            .enable_horizontal_scrollbar(true)
            .with_horizontal_scroll_link(hscroll_link);
        let scroll_area_id = cx
            .tree
            .add_child(tree_view_id, Box::new(scroll_area), None, 0);

        // TreeViewBody is the content of the ScrollArea.
        let body_id = cx
            .tree
            .add_child(scroll_area_id, Box::new(body_widget), None, 0);

        // Wire ScrollArea to its content.
        if let Some(node) = cx.tree.node_mut(scroll_area_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(body_id);
            }
        }

        // Footer is the second child of TreeView.
        cx.tree
            .add_child(tree_view_id, Box::new(footer_widget), None, 0);
    }
}
