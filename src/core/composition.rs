//! Consumed construction recipes for ordinary retained Widget/Flex subtrees.
//!
//! This unreleased source API uses the existing tree installation and layout
//! owners. Recipes own configuration until [`mount`] consumes it. Only an
//! explicit `capture()` creates a typed mount handle; dropping the output does
//! not remove the installed widgets. Construct at an existing lawful structural
//! boundary, such as [`Screen::build`](crate::core::app::Screen::build).
//!
//! ```
//! use halcyon::core::composition::{flex, mount, widget};
//! use halcyon::core::layout::FlexParams;
//! use halcyon::core::widget_tree::WidgetTree;
//! use halcyon::widgets::{flex::Flex, label::Label};
//!
//! let mut tree = WidgetTree::new();
//! let parent = tree.create_root(Box::new(Flex::column()), None, 0);
//! let ((), status) = mount(&mut tree, parent, flex(Flex::row(), (
//!     widget(Label::new("Ready")),
//!     widget(Label::new("0")).with_flex(FlexParams::fixed(40.0)).capture(),
//! )))?;
//! tree.update_widget(&status, |label, effects| {
//!     label.set_text("1");
//!     effects.invalidate_layout();
//! })?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::core::layout::FlexParams;
use crate::core::widget::Widget;
use crate::core::widget_tree::{NodeId, WidgetAccessError, WidgetHandle, WidgetTree};
use crate::widgets::flex::Flex;
use std::fmt;

/// A consumed, sealed construction recipe with an owned result.
///
/// Compose ordinary external widgets with [`widget`] and nested layouts with
/// [`flex`]. Ordinary Rust helpers may return `impl Mount<Output = ...>`.
/// This initial recipe vocabulary does not replace direct tree construction
/// or the required-role wiring of specialized composite widgets.
pub trait Mount: private::Sealed {
    type Output;
}

/// Ordered children: the empty tuple or one through eight [`Mount`] values.
/// Outputs retain the tuple shape, including uncaptured unit outputs.
pub trait Children: private::SealedChildren {
    type Output;
}

/// One owned ordinary Widget, without implicit handle capture.
pub struct WidgetRecipe<W: Widget> {
    widget: W,
    params: Option<FlexParams>,
}

/// One owned Widget whose successful installation returns a typed handle.
pub struct CapturedWidgetRecipe<W: Widget> {
    recipe: WidgetRecipe<W>,
}

/// An existing configured Flex and its ordered child recipes.
pub struct FlexRecipe<C: Children> {
    layout: Flex,
    children: C,
    params: Option<FlexParams>,
}

/// A Flex recipe returning its own typed handle and its children's outputs.
pub struct CapturedFlexRecipe<C: Children> {
    recipe: FlexRecipe<C>,
}

/// Prepare an ordinary Widget for installation. This does not mount it or
/// complete an externally unwired composite's required structural roles.
pub fn widget<W: Widget>(widget: W) -> WidgetRecipe<W> {
    WidgetRecipe {
        widget,
        params: None,
    }
}

/// Prepare the supplied Flex and children, retaining their exact configuration.
pub fn flex<C: Children>(layout: Flex, children: C) -> FlexRecipe<C> {
    FlexRecipe {
        layout,
        children,
        params: None,
    }
}

impl<W: Widget> WidgetRecipe<W> {
    /// Apply existing tree-owned FlexParams after ordinary installation.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Request the concrete installed Widget's HAL-407 handle.
    pub fn capture(self) -> CapturedWidgetRecipe<W> {
        CapturedWidgetRecipe { recipe: self }
    }
}

impl<W: Widget> CapturedWidgetRecipe<W> {
    /// Apply existing tree-owned FlexParams after ordinary installation.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.recipe.params = Some(params);
        self
    }
}

impl<C: Children> FlexRecipe<C> {
    /// Apply existing tree-owned FlexParams to this Flex in its parent.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Return this Flex's handle only after all declared children succeed.
    pub fn capture(self) -> CapturedFlexRecipe<C> {
        CapturedFlexRecipe { recipe: self }
    }
}

impl<C: Children> CapturedFlexRecipe<C> {
    /// Apply existing tree-owned FlexParams to this Flex in its parent.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.recipe.params = Some(params);
        self
    }
}

/// A refusal before installation, or a checked capture failure after candidate
/// cleanup. Cleanup retires only the newly installed candidate subtree; it does
/// not roll back arbitrary on_mount side effects or catch invariant panics.
#[derive(Debug, PartialEq, Eq)]
pub enum MountError {
    WrongPhase,
    ParentMissing { parent: NodeId },
    Access(WidgetAccessError),
}

impl fmt::Display for MountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongPhase => f.write_str("cannot mount during Layout or Paint"),
            Self::ParentMissing { parent } => write!(f, "mount parent {parent:?} is absent"),
            Self::Access(error) => write!(f, "mount capture failed: {error}"),
        }
    }
}

impl std::error::Error for MountError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Access(error) => Some(error),
            _ => None,
        }
    }
}

/// Consume a recipe beneath the immediate current parent.
///
/// Refuses Layout/Paint first, then an absent parent, before any installation.
/// The caller retains existing structural/required-role obligations; a NodeId
/// is not a durable identity. Resolve a retained handle immediately before use.
/// On a returned capture/child error, ordinary removal retires exactly this
/// candidate and its descendants. Existing siblings remain installed.
pub fn mount<R: Mount>(
    tree: &mut WidgetTree,
    parent: NodeId,
    recipe: R,
) -> Result<R::Output, MountError> {
    if crate::core::rect_authority::is_layout_authority_active()
        || crate::core::rect_authority::is_paint_phase_active()
    {
        return Err(MountError::WrongPhase);
    }
    if tree.node(parent).is_none() {
        return Err(MountError::ParentMissing { parent });
    }
    recipe
        .install(private::Install { tree, parent })
        .map(|installed| installed.output)
}

// Neither the installer nor an installed-root result can be constructed or
// obtained by external callers. The sealed lowering has no unchecked public
// entry point; all ordinary use goes through mount's owner/phase checks.
mod private {
    use super::*;

    pub struct Install<'a> {
        pub(super) tree: &'a mut WidgetTree,
        pub(super) parent: NodeId,
    }

    pub struct Installed<O> {
        pub(super) node: NodeId,
        pub(super) output: O,
    }

    pub trait Sealed: Sized {
        fn install(self, cx: Install<'_>) -> Result<Installed<<Self as Mount>::Output>, MountError>
        where
            Self: Mount;
    }

    pub trait SealedChildren: Sized {
        fn install_children(
            self,
            cx: Install<'_>,
        ) -> Result<<Self as Children>::Output, MountError>
        where
            Self: Children;
    }

    pub(super) fn insert<W: Widget>(
        cx: &mut Install<'_>,
        widget: W,
        params: Option<FlexParams>,
    ) -> NodeId {
        let node = cx.tree.add_child(cx.parent, Box::new(widget), None, 0);
        if let Some(params) = params {
            cx.tree.set_flex(node, params);
        }
        node
    }

    pub(super) fn capture<W: Widget, O>(
        cx: &mut Install<'_>,
        installed: Installed<O>,
    ) -> Result<Installed<(WidgetHandle<W>, O)>, MountError> {
        match cx.tree.widget_handle::<W>(installed.node) {
            Ok(handle) => Ok(Installed {
                node: installed.node,
                output: (handle, installed.output),
            }),
            Err(error) => {
                cx.tree.remove_node(installed.node);
                Err(MountError::Access(error))
            }
        }
    }
}

impl<W: Widget> Mount for WidgetRecipe<W> {
    type Output = ();
}
impl<W: Widget> Mount for CapturedWidgetRecipe<W> {
    type Output = WidgetHandle<W>;
}
impl<C: Children> Mount for FlexRecipe<C> {
    type Output = C::Output;
}
impl<C: Children> Mount for CapturedFlexRecipe<C> {
    type Output = (WidgetHandle<Flex>, C::Output);
}

impl<W: Widget> private::Sealed for WidgetRecipe<W> {
    fn install(
        self,
        mut cx: private::Install<'_>,
    ) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let node = private::insert(&mut cx, self.widget, self.params);
        Ok(private::Installed { node, output: () })
    }
}

impl<W: Widget> private::Sealed for CapturedWidgetRecipe<W> {
    fn install(
        self,
        mut cx: private::Install<'_>,
    ) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = self.recipe.install(private::Install {
            tree: cx.tree,
            parent: cx.parent,
        })?;
        private::capture::<W, _>(&mut cx, installed).map(|installed| private::Installed {
            node: installed.node,
            output: installed.output.0,
        })
    }
}

impl<C: Children> private::Sealed for FlexRecipe<C> {
    fn install(
        self,
        mut cx: private::Install<'_>,
    ) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let node = private::insert(&mut cx, self.layout, self.params);
        match self.children.install_children(private::Install {
            tree: cx.tree,
            parent: node,
        }) {
            Ok(output) => Ok(private::Installed { node, output }),
            Err(error) => {
                cx.tree.remove_node(node);
                Err(error)
            }
        }
    }
}

impl<C: Children> private::Sealed for CapturedFlexRecipe<C> {
    fn install(
        self,
        mut cx: private::Install<'_>,
    ) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = self.recipe.install(private::Install {
            tree: cx.tree,
            parent: cx.parent,
        })?;
        private::capture::<Flex, _>(&mut cx, installed)
    }
}

impl Children for () {
    type Output = ();
}
impl private::SealedChildren for () {
    fn install_children(
        self,
        _: private::Install<'_>,
    ) -> Result<<Self as Children>::Output, MountError> {
        Ok(())
    }
}

macro_rules! tuple_children {
    ($($name:ident),+) => {
        impl<$($name: Mount),+> Children for ($($name,)+) {
            type Output = ($($name::Output,)+);
        }
        impl<$($name: Mount),+> private::SealedChildren for ($($name,)+) {
            fn install_children(self, cx: private::Install<'_>) -> Result<<Self as Children>::Output, MountError> {
                #[allow(non_snake_case)]
                let ($($name,)+) = self;
                Ok(($($name.install(private::Install { tree: cx.tree, parent: cx.parent })?.output,)+))
            }
        }
    };
}

tuple_children!(A);
tuple_children!(A, B);
tuple_children!(A, B, C);
tuple_children!(A, B, C, D);
tuple_children!(A, B, C, D, E);
tuple_children!(A, B, C, D, E, F);
tuple_children!(A, B, C, D, E, F, G);
tuple_children!(A, B, C, D, E, F, G, H);
