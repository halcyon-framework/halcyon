//! Checked structural edits for application-owned ordinary Flex collections.

use super::{Mount, MountError, private};
use crate::{
    core::{
        layout::FlexParams,
        widget::Widget,
        widget_tree::{WidgetAccessError, WidgetHandle, WidgetTree},
    },
    widgets::flex::Flex,
};

/// A refusal to edit an ordinary Flex child collection.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ChildEditError {
    /// The current phase or an exact retained mount was unavailable.
    #[error("cannot access an editing participant: {0}")]
    Access(#[from] WidgetAccessError),
    /// The consumed recipe failed ordinary installation or capture.
    #[error("cannot install the child recipe: {0}")]
    Mount(#[from] MountError),
    /// The child is outside the specified immediate collection.
    #[error("the widget is not a direct child of the specified Flex")]
    NotAChild,
    /// The requested gap is outside the admitted sibling list.
    #[error("child gap {index} lies outside 0..={len}")]
    OutOfBounds {
        /// Requested zero-based gap.
        index: usize,
        /// Number of children in the destination list before insertion.
        len:   usize,
    },
    /// The destination is the moving child or one of its descendants.
    #[error("moving this child there would create a cycle")]
    Cycle,
    /// The collections live under different host allocations or tree roots.
    #[error("the source and destination belong to different hosts or tree roots")]
    DifferentHost,
    /// A declared order, required role or separate allocation owns this structure.
    #[error("a declared structural role or separate allocation protects this edit")]
    ProtectedRole,
    /// At least one flex coefficient is negative or nonfinite.
    #[error("flex coefficients must be finite and nonnegative")]
    InvalidFlex,
}

/// Capture the current direct children in sibling order, independent of z order.
///
/// The returned handles identify this instant's mounts. They remain subject to
/// the usual tree, lifetime and lease checks. Reading grants no edit authority.
///
/// # Errors
///
/// Returns [`ChildEditError::Access`] for an unavailable parent or child mount.
pub fn child_handles(tree: &WidgetTree, parent: &WidgetHandle<Flex>) -> Result<Vec<WidgetHandle<dyn Widget>>, ChildEditError> {
    let parent = tree.resolve_widget(parent)?;
    tree.children(parent)
        .into_iter()
        .map(|child| tree.any_widget_handle(child).map_err(Into::into))
        .collect()
}

/// Mount a recipe at a zero-based sibling gap and return its root handle and output.
///
/// Pass the live Flex of an ordinary collection you own at a construction or
/// deferred structural boundary. The last gap appends. Captured descendants and
/// the recipe's flex and z-order settings retain their ordinary meaning.
/// Installation finishes and the new root qualifies before the order is published.
///
/// # Errors
///
/// Phase, handle, role and bounds refusals precede installation. A returned
/// recipe or candidate qualification error retires only the candidate. Existing
/// hook effects and invariant panics follow the ordinary [`super::mount`] contract.
///
/// ```
/// use halcyon::core::composition::{child_handles, flex, insert_child, mount, move_child, remove_child, widget};
/// use halcyon::core::widget_tree::WidgetTree;
/// use halcyon::widgets::{flex::Flex, label::Label, text_field::TextField};
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let mut tree = WidgetTree::new();
///     let root = tree.create_root(Box::new(Flex::row()), None, 0);
///     let (drafts, (label,)) =
///         mount(&mut tree, root, flex(Flex::column(), (widget(Label::new("Details")).capture(),)).capture())?;
///     let (review, ()) = mount(&mut tree, root, flex(Flex::column(), ()).capture())?;
///
///     let (entry, field) = insert_child(&mut tree, &drafts, 0, widget(TextField::new()).capture())?;
///     assert_eq!(child_handles(&tree, &drafts)?, [entry.clone(), label.erase()]);
///     assert!(tree.set_text_field_text(&field, "Ready for review")?);
///
///     assert!(move_child(&mut tree, &drafts, &field, &review, 0)?);
///     assert_eq!(child_handles(&tree, &review)?, [entry]);
///     assert_eq!(tree.read_widget(&field, |field| field.text().to_owned())?, "Ready for review");
///
///     remove_child(&mut tree, &review, &field)?;
///     assert!(child_handles(&tree, &review)?.is_empty());
///     Ok(())
/// }
/// ```
pub fn insert_child<R: Mount>(
    tree: &mut WidgetTree,
    parent: &WidgetHandle<Flex>,
    index: usize,
    recipe: R,
) -> Result<(WidgetHandle<dyn Widget>, R::Output), ChildEditError> {
    let parent_node = tree.resolve_widget_for_mutation(parent)?;
    tree.qualify_composition_children(parent_node, &[])?;
    let mut order = tree.composition_child_order(parent_node)?;
    WidgetTree::check_composition_child_gap(index, order.len())?;

    let installed = recipe.install(private::Install::ordinary(tree, parent_node))?;
    let qualified = (|| {
        let parent = tree.resolve_widget_for_mutation(parent)?;
        let root = tree.any_widget_handle(installed.node)?;
        let child = tree.resolve_widget(&root)?;
        tree.qualify_composition_children(parent, &[child])?;

        // SPEC-HAL-408 INV-408-PUBLISH: confirm the collection and candidate before publishing the order.
        if parent != parent_node || tree.children(parent).split_last() != Some((&child, order.as_slice())) {
            return Err(ChildEditError::NotAChild);
        }

        order.insert(index, child);

        if !tree.permute_direct_children(parent, &order).map_err(|()| ChildEditError::NotAChild)? {
            // The ordinary append already installed the links. Evict its allocated host grid too.
            tree.invalidate_hit_test_grid_for(parent);
        }

        Ok(root)
    })();

    match qualified {
        Ok(root) => Ok((root, installed.output)),
        Err(error) => {
            tree.remove_node(installed.node);
            Err(error)
        }
    }
}

/// Move a live child and its full subtree without remounting it.
///
/// Own both ordinary collections, keep the same interaction domain and call
/// at a structural settlement boundary. Existing bindings, focus, capture and
/// application resources keep their current owners. The destination index is a
/// gap after excluding the moving child. Its current gap returns `false`.
///
/// # Errors
///
/// Refuses Layout or Paint, invalid handles, ineligible collections or roles,
/// a cycle, different hosts and invalid gaps before relinking either collection.
pub fn move_child<W: Widget + ?Sized>(
    tree: &mut WidgetTree,
    source: &WidgetHandle<Flex>,
    child: &WidgetHandle<W>,
    destination: &WidgetHandle<Flex>,
    index: usize,
) -> Result<bool, ChildEditError> {
    let source = tree.resolve_widget_for_mutation(source)?;
    let child = tree.resolve_widget(child)?;
    let destination = tree.resolve_widget_for_mutation(destination)?;
    tree.move_composition_child(source, child, destination, index)
}

/// Update the complete layout parameters of a direct child you own.
///
/// Equal parameters return `false` without invalidating layout or hit testing.
/// Changed parameters use the ordinary Flex layout owner.
///
/// # Errors
///
/// Refuses invalid phase, mounts, membership or roles, and negative or
/// nonfinite growth, shrink or basis coefficients.
pub fn set_child_flex<W: Widget + ?Sized>(
    tree: &mut WidgetTree,
    parent: &WidgetHandle<Flex>,
    child: &WidgetHandle<W>,
    params: FlexParams,
) -> Result<bool, ChildEditError> {
    let parent = tree.resolve_widget_for_mutation(parent)?;
    let child = tree.resolve_widget(child)?;
    tree.qualify_composition_children(parent, &[child])?;

    if [params.grow, params.shrink, params.basis]
        .into_iter()
        .any(|value| !value.is_finite() || value < 0.0)
    {
        return Err(ChildEditError::InvalidFlex);
    }

    // SPEC-HAL-408 INV-408-ORDER: the ordinary setter's mutable lookup invalidates hit testing.
    if tree.get_flex(child) == params {
        return Ok(false);
    }

    tree.set_flex(child, params);

    Ok(true)
}

/// Retire the exact direct child and its descendants through normal tree removal.
///
/// Call as the existing structural owner. The tree owns unmount and handle
/// retirement. Application resources retain their existing lifetimes.
///
/// # Errors
///
/// Refuses invalid phase, mounts, membership or roles before retiring any node.
pub fn remove_child<W: Widget + ?Sized>(tree: &mut WidgetTree, parent: &WidgetHandle<Flex>, child: &WidgetHandle<W>) -> Result<(), ChildEditError> {
    let parent = tree.resolve_widget_for_mutation(parent)?;
    let child = tree.resolve_widget(child)?;
    tree.qualify_composition_children(parent, &[child])?;
    tree.remove_node(child);
    Ok(())
}

/// Retire every direct child of an ordinary Flex collection you own.
///
/// Returns the number of direct roots retired. An empty collection returns zero
/// without invalidation. The parent stays mounted.
///
/// # Errors
///
/// Checks the phase, parent and whole direct set before the first removal.
pub fn clear_children(tree: &mut WidgetTree, parent: &WidgetHandle<Flex>) -> Result<usize, ChildEditError> {
    let parent = tree.resolve_widget_for_mutation(parent)?;
    let children = tree.composition_child_order(parent)?;
    tree.qualify_composition_children(parent, &children)?;

    // SPEC-HAL-408 INV-408-RETIRE: qualify every branch before retiring the first root.
    for &child in &children {
        tree.remove_node(child);
    }

    Ok(children.len())
}
