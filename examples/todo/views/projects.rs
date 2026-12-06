use super::super::model::{ProjectGroup, ProjectId, ProjectScope};
use halcyon::{
    core::{
        composition::{mount, tree_view},
        layout::FlexParams,
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    engines::hierarchical::NodeMeta,
    widgets::{
        tabular_view::column::{Column, ColumnId, ColumnModel},
        tree_view::TreeView,
    },
};

const NAME: ColumnId = ColumnId::from_raw(1);
const NODES: [(u64, Option<usize>, ProjectScope); 10] = [
    (1, None, ProjectScope::All),
    (10, Some(0), ProjectScope::Group(ProjectGroup::Personal)),
    (11, Some(1), ProjectScope::Leaf(ProjectId::Home)),
    (12, Some(1), ProjectScope::Leaf(ProjectId::Shopping)),
    (20, Some(0), ProjectScope::Group(ProjectGroup::Work)),
    (21, Some(4), ProjectScope::Leaf(ProjectId::Portfolio)),
    (22, Some(4), ProjectScope::Leaf(ProjectId::Website)),
    (30, Some(0), ProjectScope::Group(ProjectGroup::Learning)),
    (31, Some(7), ProjectScope::Leaf(ProjectId::Rust)),
    (32, Some(7), ProjectScope::Leaf(ProjectId::Graphics)),
];

pub(crate) fn scope_for_node(id: u64) -> Option<ProjectScope> {
    NODES.iter().find(|(node, _, _)| *node == id).map(|(_, _, scope)| *scope)
}

pub(crate) fn mount_projects(tree: &mut WidgetTree, parent: NodeId) -> WidgetHandle<TreeView> {
    let mut projects = TreeView::new();
    let nodes = NODES
        .into_iter()
        .map(|(node_id, parent_index, scope)| {
            let (depth, name, has_children) = match scope {
                ProjectScope::All => (0, "All tasks", true),
                ProjectScope::Group(group) => (1, group.name(), true),
                ProjectScope::Leaf(project) => (2, project.name(), false),
            };

            NodeMeta {
                node_id,
                parent_index,
                depth,
                has_children,
                label: name.into(),
            }
        })
        .collect();

    projects.set_tree_data(nodes);

    let mut columns = ColumnModel::new();
    columns.push(Column::with_id(NAME, 142.0).with_min_width(142.0).with_flex(1.0));

    projects.set_columns(columns);
    projects.set_tree_column(NAME);
    projects.set_column_title(NAME, "Project");

    for (index, (_, _, scope)) in NODES.iter().enumerate() {
        if !matches!(scope, ProjectScope::Leaf(_)) {
            projects.expand(index);
        }
    }

    mount(
        tree,
        parent,
        tree_view(projects)
            .with_horizontal_scrollbar(true)
            .with_flex(FlexParams::flexible(1.0))
            .capture(),
    )
    .expect("TODO project tree")
}
