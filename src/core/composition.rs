//! Build a retained screen with [`View`] or mount a widget recipe explicitly.
//!
//! Start with [`View::new`] for independent readouts, [`View::required`] when later input
//! depends on an output, or [`View::form`] for editable drafts. [`Memoized`] can share
//! an expensive calculation across outputs. Recipes include layouts, split panes, groups,
//! scroll areas, tabular views, consoles and modal frames.
//!
//! HAL408's [`mount`] consumes recipes through the existing WidgetTree and layout owners.
//! Capture returns installation metadata. Dropping it leaves the widgets mounted. Mount at a structural
//! boundary such as [`Screen::mount`](crate::core::app::Screen::mount) or legacy [`Screen::build`](crate::core::app::Screen::build).
//!
//! At those boundaries, use [`child_handles`], [`insert_child`] and [`move_child`] for ordinary Flex collections you own.
//! HAL414 form fields, HAL415 anchored bodies, HAL419 toolbar children and HAL420 document strips keep their owners.
//! A returned installation error cleans only the candidate branch. Invariant panics and external effects have no rollback.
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
//!
//! assert!(tree.set_label_text(&status, "1")?);
//! assert!(!tree.set_label_text(&status, "1")?);
//! assert_eq!(tree.read_widget(&status, |label| label.text.clone())?, "1");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::{
    core::{
        appearance::FocusCueModality,
        icon::IconId,
        layout::{Alignment, Axis, FlexParams},
        paint::{Color, LAYER_CONTENT},
        scroll_container::HorizontalScrollLink,
        widget::Widget,
        widget_tree::{ControlSubtreePlacement, NodeId, ReservedCompositionRoot, WidgetAccessError, WidgetHandle, WidgetTree},
    },
    widgets::{
        button::Button,
        console::Console,
        flex::Flex,
        groupbox::GroupBox,
        label::Label,
        list_view::{ListView, ListViewBody},
        modal_frame::ModalFrame,
        panel::Panel,
        property_editor::PropertyEditor,
        scroll_area::ScrollArea,
        split_pane::{SplitPane, SplitPaneInteractionPolicy, SplitPaneRatios},
        tab_bar::{TabBar, TabEntries, TabId},
        tabular_view::data_adapter::DataSource,
        text_block::{FormFieldMessageRole, TextBlock},
        toolbar::{Toolbar, ToolbarGroup},
        tree_view::{TreeView, TreeViewBody},
    },
};

pub use crate::core::widget_tree::{SeparatorOwner, SharedEdgeRole, SharedSurfaceEdge, SharedSurfaceError, shared_surface};

mod layers;
pub use layers::{InlineFrameRecipe, UnderlayRecipe, inline_frame, underlay};
mod viewport;
pub use viewport::{ViewportContentError, ViewportContentRecipe, viewport_content};

/// A real Panel and one owned content root, installed through the existing
/// sealed root-slot path. The output explicitly includes its typed Panel.
pub struct PanelRecipe<R: Mount> {
    content:      R,
    padding:      crate::core::layout::Padding,
    border:       (Color, f32),
    theme_border: bool,
    radius:       Option<f32>,
    drop_shadow:  bool,
    params:       Option<FlexParams>,
    z_order:      i16,
}

/// Configure one real Panel and its sole content root. Returns the Panel's
/// checked handle together with the content recipe's unchanged owned output.
/// Padding and border retain Panel's constructor defaults; theme border paint
/// is an explicit option and does not change those layout metrics.
pub fn panel<R: Mount>(content: R) -> PanelRecipe<R> {
    PanelRecipe {
        content,
        padding: crate::core::layout::Padding::all(8.0),
        border: (Color::TRANSPARENT, 1.0),
        theme_border: false,
        radius: None,
        drop_shadow: false,
        params: None,
        z_order: 0,
    }
}

impl<R: Mount> PanelRecipe<R> {
    /// Stores replacement `padding` for the Panel created at installation.
    /// The content recipe and its output remain unchanged.
    pub fn with_padding(mut self, padding: crate::core::layout::Padding) -> Self {
        self.padding = padding;
        self
    }

    /// Stores an explicit border `color` and `width`, replacing earlier values.
    /// This selects explicit border paint instead of the recipe's theme-border option.
    pub fn with_border(mut self, color: Color, width: f32) -> Self {
        self.border = (color, width);
        self.theme_border = false;
        self
    }

    /// Selects the Panel owner's theme-border paint on installation.
    /// Stored padding and border metrics remain; a later `with_border` selects explicit paint.
    pub fn with_theme_border(mut self) -> Self {
        self.theme_border = true;
        self
    }

    /// Sets the authored corners of the prospective Panel, replacing an earlier choice.
    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// Enables or disables the prospective Panel's optional decorative drop shadow.
    /// Omission preserves the ordinary flat Panel.
    pub fn with_drop_shadow(mut self, enabled: bool) -> Self {
        self.drop_shadow = enabled;
        self
    }

    /// Replaces the Panel root's placement parameters, applied after insertion.
    /// This leaves the content recipe's own placement and output unchanged.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Replaces the Panel root's `i16` sibling order with `z`.
    /// This is ordinary tree order, not a scene-layer selection.
    pub fn with_z_order(mut self, z: i16) -> Self {
        self.z_order = z;
        self
    }
}

impl<R: Mount> Mount for PanelRecipe<R> {
    /// The installed Panel's checked handle paired with exactly `R::Output`.
    /// The handle retains mount identity; the tree continues to own the widgets.
    type Output = (WidgetHandle<Panel>, R::Output);
}

impl<R: Mount> private::Sealed for PanelRecipe<R> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let reservation = cx.tree.reserve_composition_root();
        let child = reservation.node_id();
        let mut slot = Some(reservation);

        // Construct the host only after reserving its required content identity.
        let mut panel = Panel::new(child).with_border(self.border.0, self.border.1);
        panel.padding = self.padding;
        if self.theme_border {
            panel = panel.with_theme_border();
        }
        if let Some(radius) = self.radius {
            panel = panel.with_radius(radius);
        }
        panel = panel.with_drop_shadow(self.drop_shadow);

        let host = private::insert(&mut cx, panel, self.params, self.z_order);
        let content = self.content.install(private::Install::reserved(cx.tree, host, &mut slot));

        match content {
            Ok(content) => {
                assert_eq!(content.node, child);
                cx.tree
                    .set_control_subtree_order(host, &[child], ControlSubtreePlacement::Main { z_index: LAYER_CONTENT })
                    .expect("HAL-408: fresh panel body order");

                let installed = private::Installed {
                    node:   host,
                    output: content.output,
                };
                private::capture::<Panel, _>(&mut cx, installed)
            }
            Err(error) => {
                cx.tree.remove_node(host);
                if let Some(root) = slot {
                    cx.tree.release_composition_root(root)
                }
                Err(error)
            }
        }
    }
}

use std::{borrow::Cow, cell::Cell, fmt, marker::PhantomData, rc::Rc};

pub use crate::core::app::anchored_popover::{PopoverCloseReason, PopoverHandle, PopoverOpenError, PopoverStatus};
mod choice_action_popover;
pub use choice_action_popover::{
    ChoiceAction, ChoiceActionCandidate, ChoiceActionOccurrence, ChoiceActionPopover, ChoiceActionPopoverError, ChoiceActionPopoverRecipe, ChoiceActionRow,
    ChoicePopoverRequest, ChoiceSecondaryRequest, ChoiceSelectionRequest, MountedChoiceActionRow, choice_action_popover,
};
mod bar_customization;
pub use bar_customization::{
    BarCatalog, BarCatalogEntry, BarCustomization, BarCustomizationError, BarCustomizationIntent, BarCustomizationOccurrence, BarCustomizationRecipe,
    BarCustomizationRequest, BarItemAdmission, BarItemId, BarItemsRecipe, BarPreferences, MountedBarItems, MountedStatusBar, StatusBar, bar_customization,
    bar_items, reconcile_bar_items, reconcile_bar_items_with,
};
mod form_rows;
mod window_regions;
pub use form_rows::{FormRowRecipe, form_row};
pub use window_regions::{WindowRegion, WindowRegionOperation, WindowRegionRecipe, window_move_region, window_resize_region};
mod memoized;
mod view;
pub use memoized::Memoized;
pub use view::{View, ViewBuilder, ViewButton, ViewError, ViewFieldError, ViewFormBuilder, ViewMountError, ViewNotifier, ViewOutputKind, ViewTextField};

/// Mount one retained anchored body during the attached native primary base
/// Screen's `update`. Other windows, modal hosts and arbitrary tree access do
/// not authorize this operation. The ordinary recipe output is unchanged.
/// Pending means mounted, not yet visibly placed or focused. The application
/// owns draft/Apply/Cancel policy; the returned occurrence owns only its close.
/// This first profile requires finite rectangular settled anchor geometry and
/// admits no nested generic Popover or body presentation-layout animation.
/// A refused request preserves the anchor and peers. Recipe failure uses the
/// ordinary candidate cleanup; dropping the returned output does not unmount it.
/// Closing and tree retirement invalidate that occurrence's captured children.
pub fn open_popover<W: Widget, R: Mount>(tree: &mut WidgetTree, anchor: &WidgetHandle<W>, body: R) -> Result<(PopoverHandle, R::Output), PopoverOpenError> {
    crate::core::app::anchored_popover::open(tree, anchor, body)
}

/// A consumed, sealed construction recipe with an owned result.
///
/// Compose ordinary external widgets with [`widget`] and nested layouts with
/// [`flex`]. Ordinary Rust helpers may return `impl Mount<Output = ...>`.
/// This initial recipe vocabulary does not replace direct tree construction
/// or the required-role wiring of specialized composite widgets.
pub trait Mount: private::Sealed {
    /// The owned result returned after this recipe installs successfully.
    /// Capture is explicit; outputs add no automatic unmount-on-drop behavior.
    type Output;
}

/// Ordered children: a tuple of zero through eight [`Mount`] values, or a
/// consumed [`build`] closure. Tuple outputs retain their exact shape.
pub trait Children: private::SealedChildren {
    /// The children construction's exact output shape.
    /// An empty tuple yields `()`, recipe tuples yield their ordered output tuple,
    /// and [`build`] yields its closure's application-defined result.
    type Output;
}

/// Temporary construction access to the actual containing Flex, ToolbarStrip
/// or ToolbarGroup admitted by the corresponding sealed recipe.
///
/// Supplied to [`build`] and [`try_mount_flex`], with no public tree access or constructor. Its
/// borrow cannot escape in the construction result:
///
/// ```compile_fail
/// use halcyon::core::composition::{build, flex, mount, widget};
/// use halcyon::core::widget_tree::WidgetTree;
/// use halcyon::widgets::{flex::Flex, label::Label};
/// let mut tree = WidgetTree::new();
/// let parent = tree.create_root(Box::new(Flex::column()), None, 0);
/// let escaped = mount(&mut tree, parent, flex(Flex::row(), build(|scope| {
///     scope.mount(widget(Label::new("ordinary child")))?;
///     Ok(scope)
/// })));
/// ```
pub struct MountScope<'a> {
    tree:   &'a mut WidgetTree,
    parent: NodeId,
}

impl MountScope<'_> {
    /// Consume one recipe under this scope's immediate current parent, using
    /// the ordinary checked installation and candidate cleanup operation.
    pub fn mount<R: Mount>(&mut self, recipe: R) -> Result<R::Output, MountError> {
        mount(self.tree, self.parent, recipe)
    }

    /// Delegate an application-typed Flex construction under this actual scope.
    pub fn try_mount_flex<O, E>(&mut self, layout: Flex, body: impl FnOnce(&mut MountScope<'_>, WidgetHandle<Flex>) -> Result<O, E>) -> Result<O, E>
    where
        E: From<MountError>,
    {
        try_mount_flex(self.tree, self.parent, layout, body)
    }
}

/// Consumed child construction returning a caller-defined output.
/// This implements [`Children`], not [`Mount`], and installs no extra root.
pub struct BuildChildren<F, O> {
    children: F,
    output:   PhantomData<fn() -> O>,
}

/// Prepare synchronous children for an actual Flex, ToolbarStrip or ToolbarGroup.
///
/// The closure runs once after its admitted containing owner is installed. It can borrow
/// caller input, use ordinary loops/branches and return a named result. A
/// propagated error removes the enclosing candidate through its existing
/// owner; a handled child error permits subsequent mounts in the same scope.
pub fn build<F, O>(children: F) -> BuildChildren<F, O>
where
    F: FnOnce(&mut MountScope<'_>) -> Result<O, MountError>,
{
    BuildChildren { children, output: PhantomData }
}

/// One owned ordinary Widget, without implicit handle capture.
pub struct WidgetRecipe<W: Widget> {
    widget:  W,
    params:  Option<FlexParams>,
    z_order: i16,
}

/// One owned Widget whose successful installation returns a typed handle.
pub struct CapturedWidgetRecipe<W: Widget> {
    recipe: WidgetRecipe<W>,
}

/// An existing configured Flex and its ordered child recipes.
pub struct FlexRecipe<C: Children> {
    layout:   Flex,
    children: C,
    params:   Option<FlexParams>,
    z_order:  i16,
}

/// A Flex recipe returning its own typed handle and its children's outputs.
pub struct CapturedFlexRecipe<C: Children> {
    recipe: FlexRecipe<C>,
}

/// A persistent caption, one supplied control and optional wrapping help.
/// Its result is exactly the supplied control recipe's owned output.
pub struct FormFieldRecipe<R: Mount> {
    caption: String,
    control: R,
    help:    Option<String>,
    layout:  Flex,
    params:  Option<FlexParams>,
}

/// A field with an explicitly requested, independently checked error message.
pub struct FormFieldWithFeedbackRecipe<R: Mount> {
    field:         FormFieldRecipe<R>,
    initial_error: String,
    error_size:    Option<f32>,
}

/// Identity of one mounted display message; the application owns its relevance.
/// Cloning or dropping this metadata neither replaces nor removes any control.
#[derive(Clone)]
pub struct FormFieldFeedback {
    message: WidgetHandle<TextBlock>,
}

/// Prepare an ordinary field without adding a form model or focus target.
/// Caption, control, optional help and requested feedback use one vertical Flex.
/// Stock Dark uses a 4-pixel gap and smaller caption and message roles.
/// Use [`FormFieldRecipe::with_spacing`] to specify a different gap.
pub fn form_field<R: Mount>(caption: impl Into<String>, control: R) -> FormFieldRecipe<R> {
    FormFieldRecipe {
        caption: caption.into(),
        control,
        help: None,
        layout: Flex::column().with_form_spacing(),
        params: None,
    }
}

impl<R: Mount> FormFieldRecipe<R> {
    /// Stores help text for installation, replacing earlier help.
    /// Only nonempty help creates the ordinary wrapping Help-role TextBlock.
    pub fn with_help(mut self, text: impl Into<String>) -> Self {
        self.help = Some(text.into());
        self
    }

    /// Replaces spacing on the assembly's existing vertical Flex.
    /// The supplied control recipe retains its own configuration.
    pub fn with_spacing(mut self, spacing: f32) -> Self {
        self.layout = self.layout.with_spacing(spacing);
        self
    }

    /// Replaces cross-axis alignment on the assembly's existing vertical Flex.
    pub fn with_align_items(mut self, alignment: Alignment) -> Self {
        self.layout = self.layout.with_align_items(alignment);
        self
    }

    /// Apply ordinary placement to the assembly root only.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Requests an Error-role TextBlock with `initial_error`, independent of help.
    /// Mount output becomes `(R::Output, FormFieldFeedback)`. This stores display
    /// content; the application still owns validation and error relevance.
    pub fn with_feedback(self, initial_error: impl Into<String>) -> FormFieldWithFeedbackRecipe<R> {
        FormFieldWithFeedbackRecipe {
            field:         self,
            initial_error: initial_error.into(),
            error_size:    None,
        }
    }
}

impl<R: Mount> FormFieldWithFeedbackRecipe<R> {
    /// Override only the feedback text size, retaining wrapping and theme role.
    pub fn with_error_size(mut self, size: f32) -> Self {
        self.error_size = Some(size);
        self
    }
}

impl FormFieldFeedback {
    /// Project an app-admitted error into this exact message mount.
    /// Normal phase/tree/lifetime admission precedes comparison, even for equal
    /// text. Equality preserves state and dirtiness; change or clear reports
    /// local layout. The value control, focus and callbacks are never accessed.
    pub fn set_error<'a>(&self, tree: &mut WidgetTree, text: impl Into<Cow<'a, str>>) -> Result<bool, WidgetAccessError> {
        tree.update_widget(&self.message, |message, effects| {
            let changed = message.project_text(text);
            if changed {
                effects.invalidate_layout();
            }

            changed
        })
    }
}

/// A configured, unassembled ListView and its ordinary closed assembly.
/// The supplied source, columns, policy and other configuration stay authoritative.
pub struct ListViewRecipe<S: DataSource + 'static> {
    list:                 ListView<S>,
    horizontal_scrollbar: bool,
    params:               Option<FlexParams>,
    z_order:              i16,
}

/// A closed ListView recipe returning qualified host/body identity metadata.
pub struct CapturedListViewRecipe<S: DataSource + 'static> {
    recipe: ListViewRecipe<S>,
}

/// Identity of one installed closed ListView assembly, without widget ownership.
/// Dropping this value does not remove any widgets. It exposes no body mutation
/// or editor capability; those retain their existing specialized owners.
pub struct ListViewMount<S: DataSource + 'static> {
    host: WidgetHandle<ListView<S>>,
    body: WidgetHandle<ListViewBody<S>>,
}

impl<S: DataSource + 'static> ListViewMount<S> {
    /// Borrow the actual host's concrete-mount handle for checked scoped access.
    pub fn handle(&self) -> &WidgetHandle<ListView<S>> {
        &self.host
    }

    /// Resolve the original host first, then the original body, for immediate
    /// existing invalidation/geometry operations. Do not retain the returned
    /// recyclable slot across structural changes or callback reentry.
    pub fn body_node(&self, tree: &WidgetTree) -> Result<NodeId, WidgetAccessError> {
        tree.resolve_widget(&self.host)?;
        tree.resolve_widget(&self.body)
    }
}

/// Prepare one configured ListView's existing ScrollArea/body/footer assembly.
///
/// Call before taking body/footer or wiring an external scroll link. The recipe
/// owns one shared horizontal link/freeze and preserves all supplied ListView
/// configuration; it does not call `finalize_config`. Horizontal scrollbar
/// defaults to false. The unchanged direct construction path remains available
/// when an application manages a different existing assembly.
///
/// ```
/// use halcyon::core::composition::{list_view, mount, ListViewMount, MountError};
/// use halcyon::core::layout::FlexParams;
/// use halcyon::core::widget_tree::{NodeId, WidgetTree};
/// use halcyon::widgets::list_view::ListView;
/// use halcyon::widgets::tabular_view::data_adapter::DataSource;
/// fn install<S: DataSource + 'static>(
///     tree: &mut WidgetTree, parent: NodeId, configured: ListView<S>,
/// ) -> Result<ListViewMount<S>, MountError> {
///     mount(tree, parent, list_view(configured)
///         .with_horizontal_scrollbar(true)
///         .with_flex(FlexParams::flexible(1.0)).capture())
/// }
/// ```
pub fn list_view<S: DataSource + 'static>(list: ListView<S>) -> ListViewRecipe<S> {
    ListViewRecipe {
        list,
        horizontal_scrollbar: false,
        params: None,
        z_order: 0,
    }
}

impl<S: DataSource + 'static> ListViewRecipe<S> {
    /// Configure the real body ScrollArea's existing horizontal scrollbar.
    pub fn with_horizontal_scrollbar(mut self, enabled: bool) -> Self {
        self.horizontal_scrollbar = enabled;
        self
    }

    /// Apply ordinary root placement after installation.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Forward existing sibling z_order unchanged; the last value wins.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.z_order = z_order;
        self
    }

    /// Capture the actual host and body only after complete assembly.
    pub fn capture(self) -> CapturedListViewRecipe<S> {
        CapturedListViewRecipe { recipe: self }
    }
}

impl<S: DataSource + 'static> CapturedListViewRecipe<S> {
    /// Configure the real body ScrollArea's existing horizontal scrollbar.
    pub fn with_horizontal_scrollbar(mut self, enabled: bool) -> Self {
        self.recipe.horizontal_scrollbar = enabled;
        self
    }

    /// Apply ordinary root placement, preserving capture and scroll settings.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.recipe.params = Some(params);
        self
    }

    /// Forward existing sibling z_order unchanged, preserving capture.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.recipe.z_order = z_order;
        self
    }
}

/// A configured, unassembled TreeView and its ordinary closed assembly.
pub struct TreeViewRecipe {
    tree:                 TreeView,
    horizontal_scrollbar: bool,
    params:               Option<FlexParams>,
    z_order:              i16,
}

/// A closed TreeView recipe returning only the actual host's typed identity.
pub struct CapturedTreeViewRecipe {
    recipe: TreeViewRecipe,
}

/// A closed TreeView recipe returning the actual host and body identities.
pub struct CapturedTreeViewMountRecipe {
    recipe: TreeViewRecipe,
}

/// Qualified identity of one installed TreeView assembly (HAL-408 §15.1).
/// Dropping this value leaves the assembly mounted. Body mutation and wiring
/// remain with their existing owners.
pub struct TreeViewMount {
    host: WidgetHandle<TreeView>,
    body: WidgetHandle<TreeViewBody>,
}

impl TreeViewMount {
    /// Borrow the actual host's concrete-mount handle for checked scoped access.
    pub fn handle(&self) -> &WidgetHandle<TreeView> {
        &self.host
    }

    /// Resolve the original host first, then its original body, for immediate
    /// invalidation or geometry observation. The node slot is recyclable and
    /// must be resolved again after structural changes or callback reentry.
    pub fn body_node(&self, tree: &WidgetTree) -> Result<NodeId, WidgetAccessError> {
        tree.resolve_widget(&self.host)?;
        tree.resolve_widget(&self.body)
    }
}

/// Prepare a configured TreeView's existing ScrollArea/body/footer assembly
/// (HAL-408 §15). Supply an unassembled view before taking its body or footer.
/// Hierarchy, columns, expansion, selection and substrate configuration remain
/// unchanged, including an explicitly shared substrate and the existing scroll
/// link/freeze. The horizontal scrollbar defaults to false.
///
/// `capture()` returns the host handle. `capture_with_body()` also captures the
/// body identity. Dropping either output leaves the widgets mounted. Returned
/// capture errors remove the whole new candidate subtree.
/// Existing construction-invariant panics retain their contracts; the recipe
/// does not catch them or roll back arbitrary mounting effects.
pub fn tree_view(tree: TreeView) -> TreeViewRecipe {
    TreeViewRecipe {
        tree,
        horizontal_scrollbar: false,
        params: None,
        z_order: 0,
    }
}

impl TreeViewRecipe {
    /// Configure the real body ScrollArea's existing horizontal scrollbar.
    pub fn with_horizontal_scrollbar(mut self, enabled: bool) -> Self {
        self.horizontal_scrollbar = enabled;
        self
    }

    /// Apply ordinary root placement after installation; the last value wins.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Forward existing sibling z_order unchanged; the last value wins.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.z_order = z_order;
        self
    }

    /// Capture only the actual host after complete assembly and wiring.
    pub fn capture(self) -> CapturedTreeViewRecipe {
        CapturedTreeViewRecipe { recipe: self }
    }

    /// Capture the actual host and body after complete assembly and wiring.
    pub fn capture_with_body(self) -> CapturedTreeViewMountRecipe {
        CapturedTreeViewMountRecipe { recipe: self }
    }
}

impl CapturedTreeViewRecipe {
    /// Configure the real body ScrollArea, preserving capture and placement.
    pub fn with_horizontal_scrollbar(mut self, enabled: bool) -> Self {
        self.recipe.horizontal_scrollbar = enabled;
        self
    }

    /// Apply ordinary root placement, preserving capture and scroll settings.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.recipe.params = Some(params);
        self
    }

    /// Forward existing sibling z_order unchanged, preserving capture.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.recipe.z_order = z_order;
        self
    }
}

impl CapturedTreeViewMountRecipe {
    /// Configure the real body ScrollArea, preserving capture and placement.
    pub fn with_horizontal_scrollbar(mut self, enabled: bool) -> Self {
        self.recipe.horizontal_scrollbar = enabled;
        self
    }

    /// Apply ordinary root placement, preserving capture and scroll settings.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.recipe.params = Some(params);
        self
    }

    /// Forward existing sibling z_order unchanged, preserving capture.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.recipe.z_order = z_order;
        self
    }
}

/// A configured, unassembled PropertyEditor and its ordinary closed assembly.
pub struct PropertyEditorRecipe {
    editor:               PropertyEditor,
    horizontal_scrollbar: bool,
    params:               Option<FlexParams>,
    z_order:              i16,
}

/// A closed PropertyEditor recipe returning the actual host's mount identity.
pub struct CapturedPropertyEditorRecipe {
    recipe: PropertyEditorRecipe,
}

/// Prepare the existing PropertyEditor assembly (HAL-408 §16).
///
/// Supply the configured editor before creating its body or taking its footer.
/// Its data source, columns and editor policy stay authoritative. A positive
/// configured footer height includes the ordinary footer. Horizontal scrolling
/// defaults to disabled.
///
/// `capture()` returns the host handle after wiring, and dropping it leaves
/// the widgets mounted. A returned capture error removes the new subtree.
/// Construction-invariant panics retain their existing contracts.
pub fn property_editor(editor: PropertyEditor) -> PropertyEditorRecipe {
    PropertyEditorRecipe {
        editor,
        horizontal_scrollbar: false,
        params: None,
        z_order: 0,
    }
}

impl PropertyEditorRecipe {
    /// Configure the body's ScrollArea. The last setting wins.
    pub fn with_horizontal_scrollbar(mut self, enabled: bool) -> Self {
        self.horizontal_scrollbar = enabled;
        self
    }

    /// Apply ordinary root flex placement. The last setting wins.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Forward the existing sibling z-order. The last setting wins.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.z_order = z_order;
        self
    }

    /// Capture only the actual host after complete assembly and wiring.
    pub fn capture(self) -> CapturedPropertyEditorRecipe {
        CapturedPropertyEditorRecipe { recipe: self }
    }
}

impl CapturedPropertyEditorRecipe {
    /// Configure the body's ScrollArea, preserving capture and placement.
    pub fn with_horizontal_scrollbar(mut self, enabled: bool) -> Self {
        self.recipe.horizontal_scrollbar = enabled;
        self
    }

    /// Apply ordinary root flex placement, preserving capture and scroll settings.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.recipe.params = Some(params);
        self
    }

    /// Forward the existing sibling z-order, preserving capture.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.recipe.z_order = z_order;
        self
    }
}

/// A configured, unassembled Console and its ordinary closed assembly.
pub struct ConsoleRecipe {
    console: Console,
    params:  Option<FlexParams>,
    z_order: i16,
}

/// A closed Console recipe returning the actual host's mount identity.
pub struct CapturedConsoleRecipe {
    recipe: ConsoleRecipe,
}

/// Prepare the existing Console assembly (HAL-408 §17).
///
/// Supply the configured Console before creating its body. Its overflow mode
/// determines the horizontal scrollbar. The recipe retains the buffer, policy,
/// optional channel and presentation settings on the same host.
///
/// `capture()` returns the host handle after wiring both bindings. Dropping
/// that handle leaves the widgets mounted. A returned capture error removes
/// the new subtree. Construction-invariant panics retain their contracts.
pub fn console(console: Console) -> ConsoleRecipe {
    ConsoleRecipe {
        console,
        params: None,
        z_order: 0,
    }
}

impl ConsoleRecipe {
    /// Apply ordinary root flex placement. The last setting wins.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Forward the existing sibling z-order. The last setting wins.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.z_order = z_order;
        self
    }

    /// Capture only the actual host after complete assembly and wiring.
    pub fn capture(self) -> CapturedConsoleRecipe {
        CapturedConsoleRecipe { recipe: self }
    }
}

impl CapturedConsoleRecipe {
    /// Apply ordinary root flex placement, preserving capture.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.recipe.params = Some(params);
        self
    }

    /// Forward the existing sibling z-order, preserving capture.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.recipe.z_order = z_order;
        self
    }
}

/// Prepare an ordinary Widget for installation. This does not mount it or
/// complete an externally unwired composite's required structural roles.
pub fn widget<W: Widget>(widget: W) -> WidgetRecipe<W> {
    WidgetRecipe {
        widget,
        params: None,
        z_order: 0,
    }
}

/// Prepare the supplied Flex and children, retaining their exact configuration.
pub fn flex<C: Children>(layout: Flex, children: C) -> FlexRecipe<C> {
    FlexRecipe {
        layout,
        children,
        params: None,
        z_order: 0,
    }
}

/// Consumed Toolbar configuration and actual direct strip children (HAL419 §7).
///
/// Mount produces exactly `C::Output`, without an unused root handle or an
/// inserted convenience Flex. Children retain their ordinary output shapes,
/// order and borrows. Configuration starts with no explicit root FlexParams
/// and sibling z-order 0; construction alone installs no tree.
pub struct ToolbarRecipe<C: Children> {
    /// Owned band configuration, assembled through Toolbar's existing topology.
    toolbar: Toolbar,

    /// Consumed children installed directly under the actual strip.
    children: C,

    /// Optional placement of the outer root in its parent, not strip children.
    params: Option<FlexParams>,

    /// Root sibling order, independent of scene layers.
    z_order: i16,
}

/// Toolbar recipe requesting root capture after complete successful assembly.
///
/// Mount output is `(WidgetHandle<Toolbar>, C::Output)`. Capture adds no second
/// tree, UI lifetime owner or public raw strip/scroll/parent capability.
pub struct CapturedToolbarRecipe<C: Children> {
    /// Same consumed configuration and children, with opt-in root capture.
    recipe: ToolbarRecipe<C>,
}

/// Consumed ordinary ToolbarGroup configuration and its actual direct children.
///
/// Mount produces exactly `C::Output`; no convenience layout or unused root
/// handle is inserted. Initial root placement is unspecified and z-order is 0.
pub struct ToolbarGroupRecipe<C: Children> {
    /// Owned group and its existing ordinary Flex identity.
    group: ToolbarGroup,

    /// Consumed direct group children with their original output shapes.
    children: C,

    /// Optional placement of the group root in its parent.
    params: Option<FlexParams>,

    /// Root sibling order, not a scene-layer override.
    z_order: i16,
}

/// Group recipe requesting root capture only after complete successful assembly.
///
/// Mount output is `(WidgetHandle<ToolbarGroup>, C::Output)`; ordinary controls
/// retain their own lifetime/input owners and the recipe exposes no raw parent.
pub struct CapturedToolbarGroupRecipe<C: Children> {
    /// Same consumed group/children configuration with root capture requested.
    recipe: ToolbarGroupRecipe<C>,
}

/// Prepare owned Toolbar configuration and consumed direct strip children.
///
/// This installs no tree. On Mount, the existing band/scroll/strip assembly is
/// reused and output remains exactly `C::Output`. Defaults are no explicit root
/// FlexParams and z-order 0; use `capture` only when a root handle is wanted.
pub fn toolbar<C: Children>(toolbar: Toolbar, children: C) -> ToolbarRecipe<C> {
    ToolbarRecipe {
        toolbar,
        children,
        params: None,
        z_order: 0,
    }
}

/// Prepare owned ToolbarGroup configuration and consumed direct group children.
///
/// Construction installs nothing; Mount retains exactly `C::Output`, child order
/// and normal failure behavior. Defaults are no explicit root FlexParams and
/// z-order 0, without a convenience Flex or raw parent capability.
pub fn toolbar_group<C: Children>(group: ToolbarGroup, children: C) -> ToolbarGroupRecipe<C> {
    ToolbarGroupRecipe {
        group,
        children,
        params: None,
        z_order: 0,
    }
}

impl<C: Children> ToolbarRecipe<C> {
    /// Replace the outer root's parent-placement parameters only. The last setting
    /// wins before or after capture; Toolbar configuration and child outputs remain.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Replace root sibling order with this i16, not a scene layer. Last setting
    /// wins across capture without changing Toolbar configuration or child output.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.z_order = z_order;
        self
    }

    /// Request a root handle after complete successful assembly and children.
    /// Mount output becomes `(WidgetHandle<Toolbar>, C::Output)`; this wrapper
    /// preserves configuration/placement rather than constructing another owner.
    pub fn capture(self) -> CapturedToolbarRecipe<C> {
        CapturedToolbarRecipe { recipe: self }
    }
}

impl<C: Children> CapturedToolbarRecipe<C> {
    /// Replace only root parent placement, with the same last-setting behavior
    /// as before capture. The root handle and exact child output shape remain.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.recipe.params = Some(params);
        self
    }

    /// Replace only the root's i16 sibling order, not a scene layer. Last setting
    /// wins; captured/child outputs and owned Toolbar configuration remain exact.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.recipe.z_order = z_order;
        self
    }
}

impl<C: Children> ToolbarGroupRecipe<C> {
    /// Replace only the group root's placement in its parent. The last setting
    /// wins before or after capture, retaining group configuration/child output.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Replace the root's i16 sibling order, not a scene-layer value. Last setting
    /// wins across capture while group configuration and child outputs remain.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.z_order = z_order;
        self
    }

    /// Request capture after all group children install successfully. Mount output
    /// becomes `(WidgetHandle<ToolbarGroup>, C::Output)`, retaining configuration.
    pub fn capture(self) -> CapturedToolbarGroupRecipe<C> {
        CapturedToolbarGroupRecipe { recipe: self }
    }
}

impl<C: Children> CapturedToolbarGroupRecipe<C> {
    /// Replace root parent placement with the same last-setting behavior as before
    /// capture. Group configuration and the exact handle/child outputs remain.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.recipe.params = Some(params);
        self
    }

    /// Replace only root sibling order using the existing i16; no scene-layer
    /// interpretation is added. Last setting wins and child output stays exact.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.recipe.z_order = z_order;
        self
    }
}

impl<C: Children> Mount for ToolbarRecipe<C> {
    /// Exactly the actual strip children's `C::Output`, with no implicit root handle.
    type Output = C::Output;
}

impl<C: Children> Mount for CapturedToolbarRecipe<C> {
    /// The fully assembled Toolbar handle paired with the exact strip-child output.
    type Output = (WidgetHandle<Toolbar>, C::Output);
}

impl<C: Children> Mount for ToolbarGroupRecipe<C> {
    /// Exactly the direct group children's `C::Output`, without an extra root handle.
    type Output = C::Output;
}

impl<C: Children> Mount for CapturedToolbarGroupRecipe<C> {
    /// The installed ToolbarGroup handle paired with the exact direct-child output.
    type Output = (WidgetHandle<ToolbarGroup>, C::Output);
}

impl<C: Children> private::Sealed for ToolbarRecipe<C> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        // Respect the ordinary/reserved root slot, then establish the real strip owner.
        let node = private::insert(&mut cx, self.toolbar, self.params, self.z_order);
        let assembly = Toolbar::mount_infrastructure(cx.tree, node);

        // A returned child failure retires only this new candidate and descendants;
        // it preserves existing siblings and the original error, not external effects.
        match self.children.install_children(private::Install::ordinary(cx.tree, assembly.content)) {
            Ok(output) => Ok(private::Installed { node, output }),
            Err(error) => {
                cx.tree.remove_node(node);
                Err(error)
            }
        }
    }
}

impl<C: Children> private::Sealed for ToolbarGroupRecipe<C> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let node = private::insert(&mut cx, self.group, self.params, self.z_order);

        // Keep rollback local to this new candidate; propagate the child's error.
        match self.children.install_children(private::Install::ordinary(cx.tree, node)) {
            Ok(output) => Ok(private::Installed { node, output }),
            Err(error) => {
                cx.tree.remove_node(node);
                Err(error)
            }
        }
    }
}

// Requested root capture follows successful infrastructure/child installation.
impl<C: Children> private::Sealed for CapturedToolbarRecipe<C> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = self.recipe.install(cx.reborrow())?;
        private::capture::<Toolbar, _>(&mut cx, installed)
    }
}

impl<C: Children> private::Sealed for CapturedToolbarGroupRecipe<C> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = self.recipe.install(cx.reborrow())?;
        private::capture::<ToolbarGroup, _>(&mut cx, installed)
    }
}

/// An ordinary Button and its explicit caption recipe (HAL-408 §21).
pub struct ButtonMountRecipe<R: Mount> {
    button:  Button,
    caption: R,
    params:  Option<FlexParams>,
    z_order: i16,
}

/// Prepare an ordinary Button that binds its single caption root during [`mount`].
///
/// The result is the caption recipe's owned output. Dropping it leaves the
/// Button and caption mounted. A returned caption error removes the candidate
/// Button and its descendants while preserving existing siblings.
pub fn button<R: Mount>(caption: R) -> ButtonMountRecipe<R> {
    ButtonMountRecipe {
        button: Button::new_explicit_child(None),
        caption,
        params: None,
        z_order: 0,
    }
}

impl<R: Mount> ButtonMountRecipe<R> {
    /// Forwards the existing Button focus-cue policy without changing focus or activation.
    pub fn with_focus_cue_modality(mut self, modality: FocusCueModality) -> Self {
        self.button = self.button.with_focus_cue_modality(modality);
        self
    }

    /// Set the callback for ordinary Button activation.
    pub fn on_click<F: FnMut() + 'static>(mut self, callback: F) -> Self {
        self.button = self.button.on_click(callback);
        self
    }

    /// Set the Button's placement within its parent layout.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Set the Button's outer z-order.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.z_order = z_order;
        self
    }
}

impl<R: Mount> Mount for ButtonMountRecipe<R> {
    /// Exactly the caption recipe's `R::Output`; the Button host is not implicitly captured.
    type Output = R::Output;
}

impl<R: Mount> private::Sealed for ButtonMountRecipe<R> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let host = private::insert(&mut cx, self.button, self.params, self.z_order);
        match self.caption.install(private::Install::ordinary(cx.tree, host)) {
            Ok(caption) => {
                let button = cx
                    .tree
                    .node_mut(host)
                    .expect("HAL-408: installed Button host")
                    .widget_mut()
                    .as_any_mut()
                    .downcast_mut::<Button>()
                    .expect("HAL-408: Button host type");
                assert!(button.child.is_none(), "HAL-408: Button caption binds once during construction");
                button.child = Some(caption.node);

                Ok(private::Installed {
                    node:   host,
                    output: caption.output,
                })
            }
            Err(error) => {
                cx.tree.remove_node(host);
                Err(error)
            }
        }
    }
}

/// An ordinary GroupBox and its single content recipe (HAL-408 §18).
pub struct GroupBoxMountRecipe<R: Mount> {
    label:      String,
    content:    R,
    padding:    Option<f32>,
    label_size: Option<f32>,
    background: Option<Color>,
    params:     Option<FlexParams>,
    z_order:    i16,
}

/// Prepare a GroupBox that binds its content root during [`mount`].
///
/// The result is the content recipe's owned output. Dropping it leaves the
/// group mounted. A returned content error removes the candidate group and
/// its descendants while preserving existing siblings.
pub fn group_box<R: Mount>(label: impl Into<String>, content: R) -> GroupBoxMountRecipe<R> {
    GroupBoxMountRecipe {
        label: label.into(),
        content,
        padding: None,
        label_size: None,
        background: None,
        params: None,
        z_order: 0,
    }
}

impl<R: Mount> GroupBoxMountRecipe<R> {
    /// Set the group's uniform content padding.
    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Set the legend's font size in logical units.
    pub fn with_label_size(mut self, size: f32) -> Self {
        self.label_size = Some(size);
        self
    }

    /// Set the group's background through the existing GroupBox override.
    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Set the group's placement within its parent layout.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Set the group's outer z-order.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.z_order = z_order;
        self
    }
}

impl<R: Mount> Mount for GroupBoxMountRecipe<R> {
    /// Exactly the content recipe's `R::Output`, without an implicit GroupBox handle.
    type Output = R::Output;
}

impl<R: Mount> private::Sealed for GroupBoxMountRecipe<R> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let mut group = GroupBox::empty(self.label);
        if let Some(padding) = self.padding {
            group = group.with_padding(padding);
        }

        if let Some(size) = self.label_size {
            group = group.with_label_size(size);
        }

        if let Some(color) = self.background {
            group = group.with_background(color);
        }

        let host = private::insert(&mut cx, group, self.params, self.z_order);
        match self.content.install(private::Install::ordinary(cx.tree, host)) {
            Ok(content) => {
                let group = cx
                    .tree
                    .node_mut(host)
                    .expect("HAL-408: installed GroupBox host")
                    .widget_mut()
                    .as_any_mut()
                    .downcast_mut::<GroupBox>()
                    .expect("HAL-408: GroupBox host type");
                assert!(group.content.is_none(), "HAL-408: GroupBox content binds once during construction");
                group.content = Some(content.node);

                Ok(private::Installed {
                    node:   host,
                    output: content.output,
                })
            }
            Err(error) => {
                cx.tree.remove_node(host);
                Err(error)
            }
        }
    }
}

/// An ordinary vertical ScrollArea and its single content recipe (HAL-408 §19).
pub struct ScrollAreaMountRecipe<R: Mount> {
    content:              R,
    horizontal_scrollbar: bool,
    params:               Option<FlexParams>,
    z_order:              i16,
}

/// Prepare an ordinary vertical ScrollArea with one content root.
///
/// [`mount`] wires the installed content before first layout and returns the
/// content recipe's owned output. Dropping the output leaves the area mounted.
/// A returned content error removes the candidate area and its descendants.
pub fn scroll_area<R: Mount>(content: R) -> ScrollAreaMountRecipe<R> {
    ScrollAreaMountRecipe {
        content,
        horizontal_scrollbar: false,
        params: None,
        z_order: 0,
    }
}

/// A checked document strip with real ordinary Close controls, one selector
/// and one viewport. Document lifetime and action enrollment remain app-owned.
pub struct DocumentTabsRecipe {
    bar:     TabBar,
    closes:  Vec<(TabId, Button)>,
    params:  Option<FlexParams>,
    z_order: i16,
}

/// A document-strip preparation or checked projection refusal.
/// The operation being called determines which variants it can produce;
/// structural installation and application action-binding acceptance remain separate.
#[derive(Debug, PartialEq, Eq)]
pub enum DocumentTabsError {
    /// Carries an underlying composition mount refusal.
    Mount(MountError),

    /// Checked strip access or capture of a new Close handle was refused.
    Access(WidgetAccessError),

    /// The retained viewport, selector or Close-child topology no longer matches the assembly.
    InvalidTopology,

    /// A supplied Close ID occurs more than once.
    DuplicateClose(TabId),

    /// A supplied Close ID is absent from the corresponding TabBar entries.
    UnknownEntry(TabId),

    /// Added Buttons do not exactly cover the requested new Close IDs, or contain duplicates.
    NewRolesMismatch,
}

impl fmt::Display for DocumentTabsError {
    /// Formats the fixed document-strip refusal prefix followed by this value's Debug representation.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "document strip projection refused: {self:?}")
    }
}

impl std::error::Error for DocumentTabsError {}

fn validate_close_keys(bar: &TabBar, keys: &[TabId]) -> Result<(), DocumentTabsError> {
    // Close IDs form a unique subset of the supplied entries.
    // Duplicate refusal precedes membership refusal for each requested ID.
    let mut seen = std::collections::HashSet::with_capacity(keys.len());
    for &id in keys {
        if !seen.insert(id) {
            return Err(DocumentTabsError::DuplicateClose(id));
        }

        if !bar.entries().iter().any(|entry| entry.id == id) {
            return Err(DocumentTabsError::UnknownEntry(id));
        }
    }

    Ok(())
}

/// Validates the supplied Close-ID set before preparing a document-strip recipe.
/// Each ID must occur once and belong to `bar`; entries without a Close role are
/// allowed. The supplied Buttons retain their configuration and callbacks.
/// Construction installs no nodes or action bindings.
///
/// # Errors
///
/// Returns `DuplicateClose` or `UnknownEntry` in supplied Close order.
pub fn document_tabs(bar: TabBar, closes: Vec<(TabId, Button)>) -> Result<DocumentTabsRecipe, DocumentTabsError> {
    validate_close_keys(&bar, &closes.iter().map(|(id, _)| *id).collect::<Vec<_>>())?;
    Ok(DocumentTabsRecipe {
        bar,
        closes,
        params: None,
        z_order: 0,
    })
}

impl DocumentTabsRecipe {
    /// Replaces the outer viewport's parent-placement parameters; the last setting wins.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Replaces the outer viewport's `i16` sibling order with `z`, without selecting a scene layer.
    pub fn with_z_order(mut self, z: i16) -> Self {
        self.z_order = z;
        self
    }
}

/// Concrete mount-bound strip capability. Dropping it leaves the branch mounted.
pub struct MountedDocumentTabs {
    viewport: WidgetHandle<ScrollArea>,
    bar:      WidgetHandle<TabBar>,
    closes:   Vec<(TabId, WidgetHandle<Button>)>,
    axis:     Axis,
}

impl MountedDocumentTabs {
    /// Clones the stored Close Button handle for `id`, or returns `None` when no
    /// such role is retained. This lookup neither resolves the mount nor grants
    /// action-binding authority; the eventual receiving owner must revalidate both.
    pub fn close_handle(&self, id: TabId) -> Option<WidgetHandle<Button>> {
        self.closes.iter().find(|(key, _)| *key == id).map(|(_, handle)| handle.clone())
    }

    fn qualify(&self, tree: &WidgetTree) -> Result<(NodeId, NodeId, Vec<(TabId, NodeId)>), DocumentTabsError> {
        let viewport = tree.resolve_widget_for_mutation(&self.viewport).map_err(DocumentTabsError::Access)?;
        let bar = tree.resolve_widget_for_mutation(&self.bar).map_err(DocumentTabsError::Access)?;

        let valid = tree
            .read_widget(&self.viewport, |area| area.content() == bar && area.document_strip_axis() == Some(self.axis))
            .map_err(DocumentTabsError::Access)?
            && tree
                .read_widget(&self.bar, |bar| bar.is_composed() && bar.axis() == self.axis)
                .map_err(DocumentTabsError::Access)?;

        if !valid || tree.parent(bar) != Some(viewport) || tree.children(viewport) != [bar] {
            return Err(DocumentTabsError::InvalidTopology);
        }

        let mut roles = Vec::with_capacity(self.closes.len());
        for (id, handle) in &self.closes {
            let node = tree.resolve_widget_for_mutation(handle).map_err(DocumentTabsError::Access)?;
            if tree.parent(node) != Some(bar) {
                return Err(DocumentTabsError::InvalidTopology);
            }
            roles.push((*id, node));
        }

        // Reject extra or reordered direct children as well as missing roles.
        if tree.children(bar) != roles.iter().map(|(_, node)| *node).collect::<Vec<_>>() {
            return Err(DocumentTabsError::InvalidTopology);
        }

        Ok((viewport, bar, roles))
    }

    /// Qualifies the retained viewport, selector and Close topology, then delegates
    /// `active` to the existing TabBar setter and unconditionally reports local paint.
    /// Domain activation and Close-action enrollment retain their application owners.
    ///
    /// # Errors
    ///
    /// Returns checked access or topology refusals before changing the selector.
    pub fn set_active_tab(&self, tree: &mut WidgetTree, active: Option<TabId>) -> Result<(), DocumentTabsError> {
        self.qualify(tree)?;
        tree.update_widget(&self.bar, |bar, effects| {
            bar.set_active_tab(active);
            effects.invalidate_paint();
        })
        .map_err(DocumentTabsError::Access)
    }

    /// Projects a replacement entry/Close-role set into this exact retained strip.
    /// `close_keys` must be unique members of `entries`; `added` must contain exactly
    /// one Button for every requested Close ID not retained from the old role set.
    /// Retained roles keep their original handles, widget configuration and bindings.
    ///
    /// The published roles follow entry order. Only handles for newly installed
    /// Buttons are returned, in `added` order, for enrollment by this application's
    /// existing owner. Publishing structure does not accept a domain action binding.
    /// The selector receives its ordinary entries/roles update, retiring Close nodes
    /// are removed, and the viewport reports layout dirtiness.
    ///
    /// # Errors
    ///
    /// Access/topology qualification, duplicate/unknown Close IDs and an incomplete
    /// or duplicate `added` set refuse before publication. A returned preparation
    /// failure removes only newly inserted candidates; external mounting effects
    /// are not rolled back.
    ///
    /// # Panics
    ///
    /// Internal retained-selector or complete paint-order expectation failures during
    /// publication retain their existing panic behavior.
    pub fn project(
        &mut self,
        tree: &mut WidgetTree,
        entries: TabEntries,
        close_keys: &[TabId],
        added: Vec<(TabId, Button)>,
    ) -> Result<Vec<(TabId, WidgetHandle<Button>)>, DocumentTabsError> {
        let (viewport, bar, old) = self.qualify(tree)?;

        // Validate the requested Close set before inserting any candidate.
        // IDs must be unique members of the replacement entries; other entries need no Close.
        let mut seen = std::collections::HashSet::with_capacity(close_keys.len());
        for &id in close_keys {
            if !seen.insert(id) {
                return Err(DocumentTabsError::DuplicateClose(id));
            }

            if !entries.entries().iter().any(|entry| entry.id == id) {
                return Err(DocumentTabsError::UnknownEntry(id));
            }
        }

        let required: std::collections::HashSet<_> = close_keys.iter().copied().filter(|id| !old.iter().any(|(key, _)| key == id)).collect();
        let supplied: std::collections::HashSet<_> = added.iter().map(|(id, _)| *id).collect();

        if supplied != required || supplied.len() != added.len() {
            return Err(DocumentTabsError::NewRolesMismatch);
        }

        let mut candidates = Vec::with_capacity(added.len());
        for (id, button) in added {
            let node = tree.add_child(bar, Box::new(button), None, 0);
            match tree.widget_handle::<Button>(node) {
                Ok(handle) => candidates.push((id, node, handle)),
                Err(error) => {
                    tree.remove_node(node);
                    for (_, candidate, _) in candidates {
                        tree.remove_node(candidate);
                    }
                    return Err(DocumentTabsError::Access(error));
                }
            }
        }

        // Candidate capture is complete; qualify the full permutation before publication.
        let mut roles = Vec::with_capacity(close_keys.len());
        let mut handles = Vec::with_capacity(close_keys.len());
        for entry in entries.entries().iter().filter(|entry| seen.contains(&entry.id)) {
            if let Some((_, node, handle)) = candidates.iter().find(|(id, _, _)| *id == entry.id) {
                roles.push((entry.id, *node));
                handles.push((entry.id, handle.clone()));
            } else {
                let (_, node) = old.iter().find(|(id, _)| *id == entry.id).expect("validated retained role");
                roles.push((entry.id, *node));
                handles.push((entry.id, self.close_handle(entry.id).expect("retained handle")));
            }
        }

        // The complete permutation includes retiring roles until publication.
        let mut order: Vec<_> = roles.iter().map(|(_, node)| *node).collect();
        order.extend(old.iter().filter(|(id, _)| !seen.contains(id)).map(|(_, node)| *node));

        if tree.permute_direct_children(bar, &order).is_err() {
            for (_, node, _) in candidates {
                tree.remove_node(node);
            }
            return Err(DocumentTabsError::InvalidTopology);
        }

        tree.update_widget(&self.bar, |bar, effects| {
            bar.set_entries(entries);
            bar.set_close_roles(roles);
            effects.invalidate_layout();
        })
        .expect("qualified retained selector");

        for (id, node) in old {
            if !seen.contains(&id) {
                tree.remove_node(node);
            }
        }

        // PM-007 foreground order is separate from the real sibling permutation.
        // Ordinary Button paint must cover the selector face beneath its suffix.
        tree.set_control_subtree_order(bar, &tree.children(bar), ControlSubtreePlacement::Main { z_index: 16 })
            .expect("complete Close paint group");
        self.closes = handles;
        tree.mark_layout_dirty(viewport);

        Ok(candidates.into_iter().map(|(id, _, handle)| (id, handle)).collect())
    }
}

impl Mount for DocumentTabsRecipe {
    /// The complete strip's retained viewport/selector/Close-role capability.
    type Output = MountedDocumentTabs;
}

impl private::Sealed for DocumentTabsRecipe {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<MountedDocumentTabs>, MountError> {
        let axis = self.bar.axis();
        let viewport = private::insert(&mut cx, ScrollArea::new_unwired().with_document_strip_sizing(axis), self.params, self.z_order);

        // Assemble all structural roles before exposing their retained capability.
        let installed = (|| {
            let viewport_handle = cx.tree.widget_handle::<ScrollArea>(viewport).map_err(MountError::Access)?;
            let bar = cx.tree.add_child(viewport, Box::new(self.bar), None, 0);
            let bar_handle = cx.tree.widget_handle::<TabBar>(bar).map_err(MountError::Access)?;
            let mut closes = Vec::with_capacity(self.closes.len());
            let mut roles = Vec::with_capacity(self.closes.len());
            for (id, button) in self.closes {
                let node = cx.tree.add_child(bar, Box::new(button), None, 0);
                closes.push((id, cx.tree.widget_handle::<Button>(node).map_err(MountError::Access)?));
                roles.push((id, node));
            }

            // Publish Close roles in entry order, independently of constructor argument order.
            let entries = cx
                .tree
                .read_widget(&bar_handle, |bar| bar.entries().iter().map(|entry| entry.id).collect::<Vec<_>>())
                .map_err(MountError::Access)?;
            roles.sort_by_key(|(id, _)| entries.iter().position(|key| key == id).expect("validated role"));
            closes.sort_by_key(|(id, _)| entries.iter().position(|key| key == id).expect("validated role"));

            cx.tree
                .permute_direct_children(bar, &roles.iter().map(|(_, node)| *node).collect::<Vec<_>>())
                .expect("complete installed Close permutation");
            cx.tree
                .set_control_subtree_order(bar, &cx.tree.children(bar), ControlSubtreePlacement::Main { z_index: 16 })
                .expect("Close foreground group");
            cx.tree
                .update_widget(&bar_handle, |bar, _| bar.set_close_roles(roles))
                .map_err(MountError::Access)?;
            cx.tree
                .update_widget(&viewport_handle, |area, _| area.wire_content(bar))
                .map_err(MountError::Access)?;

            Ok(MountedDocumentTabs {
                viewport: viewport_handle,
                bar: bar_handle,
                closes,
                axis,
            })
        })();

        match installed {
            Ok(output) => Ok(private::Installed { node: viewport, output }),
            Err(error) => {
                cx.tree.remove_node(viewport);
                Err(error)
            }
        }
    }
}

impl<R: Mount> ScrollAreaMountRecipe<R> {
    /// Opt in to ordinary horizontal overflow scrolling (HAL-408 §23).
    ///
    /// The last setting wins. Horizontal scrolling defaults to disabled, and
    /// vertical scrolling remains enabled. The bar appears only for overflow.
    pub fn with_horizontal_scrollbar(mut self, enabled: bool) -> Self {
        self.horizontal_scrollbar = enabled;
        self
    }

    /// Set the area's placement within its parent layout.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Set the area's outer z-order.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.z_order = z_order;
        self
    }
}

impl<R: Mount> Mount for ScrollAreaMountRecipe<R> {
    /// Exactly the wired content recipe's `R::Output`, without an implicit area handle.
    type Output = R::Output;
}

impl<R: Mount> private::Sealed for ScrollAreaMountRecipe<R> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let host = private::insert(&mut cx, ScrollArea::new_unwired().enable_horizontal_scrollbar(self.horizontal_scrollbar), self.params, self.z_order);
        match self.content.install(private::Install::ordinary(cx.tree, host)) {
            Ok(content) => {
                cx.tree
                    .node_mut(host)
                    .expect("HAL-408: installed ScrollArea host")
                    .widget_mut()
                    .as_any_mut()
                    .downcast_mut::<ScrollArea>()
                    .expect("HAL-408: ScrollArea host type")
                    .wire_content(content.node);

                Ok(private::Installed {
                    node:   host,
                    output: content.output,
                })
            }
            Err(error) => {
                cx.tree.remove_node(host);
                Err(error)
            }
        }
    }
}

/// An ordinary SplitPane and its two ordered panel recipes (HAL-408 §22).
pub struct SplitPaneRecipe<L: Mount, R: Mount> {
    axis:               Axis,
    leading:            L,
    trailing:           R,
    initial_ratio:      Option<f32>,
    preferred_ratios:   Option<SplitPaneRatios>,
    leading_min:        Option<f32>,
    trailing_min:       Option<f32>,
    interaction_policy: Option<SplitPaneInteractionPolicy>,
    compact_gutter:     Option<bool>,
    on_ratio_changed:   Option<Box<dyn FnMut(f32)>>,
    params:             Option<FlexParams>,
    z_order:            i16,
}

/// A SplitPane recipe that also captures the installed host after both panels.
pub struct CapturedSplitPaneRecipe<L: Mount, R: Mount> {
    recipe: SplitPaneRecipe<L, R>,
}

/// Prepare an ordinary SplitPane with one leading and one trailing root.
///
/// [`mount`] checks the structural phase and immediate parent first, then
/// installs the host and its direct panels in leading, trailing order before
/// first layout. Horizontal places the auxiliary pane on the right, and
/// vertical places it below. Unspecified settings use the SplitPane defaults.
/// Repeating a setting takes its last value, and each panel keeps its placement.
///
/// The result is `(L::Output, R::Output)`. Dropping it leaves the widgets mounted.
/// A returned panel error removes the candidate subtree and preserves the
/// original error and existing siblings. Construction invariant panics retain
/// their existing contracts.
pub fn split_pane<L: Mount, R: Mount>(axis: Axis, leading: L, trailing: R) -> SplitPaneRecipe<L, R> {
    SplitPaneRecipe {
        axis,
        leading,
        trailing,
        initial_ratio: None,
        preferred_ratios: None,
        leading_min: None,
        trailing_min: None,
        interaction_policy: None,
        compact_gutter: None,
        on_ratio_changed: None,
        params: None,
        z_order: 0,
    }
}

impl<L: Mount, R: Mount> SplitPaneRecipe<L, R> {
    /// Configure both starting preferences and the authored reset through
    /// [`SplitPane::initial_ratio()`], including its raw clamping/NaN behavior.
    ///
    /// A retained [`Self::with_preferred_ratios()`] seed is applied afterward,
    /// regardless of recipe option order, without replacing this reset baseline.
    pub fn initial_ratio(mut self, ratio: f32) -> Self {
        self.initial_ratio = Some(ratio);
        self
    }

    /// Retain the validated pair for the split's construction.
    ///
    /// Installation applies [`SplitPane::with_preferred_ratios()`] after any
    /// [`Self::initial_ratio()`], regardless of recipe option order. Reset,
    /// placement and child identity are preserved; seeding invokes no callback.
    /// This recipe holds construction data, not a live preference owner.
    pub fn with_preferred_ratios(mut self, ratios: SplitPaneRatios) -> Self {
        self.preferred_ratios = Some(ratios);
        self
    }

    /// Set the leading panel's minimum along the split axis.
    pub fn leading_min(mut self, min: f32) -> Self {
        self.leading_min = Some(min);
        self
    }

    /// Set the trailing panel's minimum along the split axis.
    pub fn trailing_min(mut self, min: f32) -> Self {
        self.trailing_min = Some(min);
        self
    }

    /// Set the divider's existing interaction policy.
    pub fn with_interaction_policy(mut self, policy: SplitPaneInteractionPolicy) -> Self {
        self.interaction_policy = Some(policy);
        self
    }

    /// Select the ordinary zero-allocation compact gutter when enabled.
    pub fn with_compact_gutter(mut self, compact: bool) -> Self {
        self.compact_gutter = Some(compact);
        self
    }

    /// Install the advisory callback through [`SplitPane::on_ratio_changed()`].
    ///
    /// Notifications can include previews and constrained active-cancellation
    /// values; they are not commits. Release adds no callback. Capture settled
    /// preferences with [`SplitPane::preferred_ratios()`] on the current mount.
    pub fn on_ratio_changed<F: FnMut(f32) + 'static>(mut self, callback: F) -> Self {
        self.on_ratio_changed = Some(Box::new(callback));
        self
    }

    /// Set the SplitPane host's placement within its parent layout.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Set the SplitPane host's outer z-order.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.z_order = z_order;
        self
    }

    /// Return `(WidgetHandle<SplitPane>, (L::Output, R::Output))` from [`mount`].
    ///
    /// Capture checks the host after both panels succeed. A capture refusal
    /// retires the candidate through ordinary removal. The handle owns only
    /// mount identity and dropping it leaves the split installed.
    pub fn capture(self) -> CapturedSplitPaneRecipe<L, R> {
        CapturedSplitPaneRecipe { recipe: self }
    }
}

impl<L: Mount, R: Mount> CapturedSplitPaneRecipe<L, R> {
    /// Set the SplitPane host's placement within its parent layout.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.recipe = self.recipe.with_flex(params);
        self
    }

    /// Set the SplitPane host's outer z-order.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.recipe = self.recipe.with_z_order(z_order);
        self
    }
}

impl<L: Mount, R: Mount> Mount for SplitPaneRecipe<L, R> {
    /// The leading and trailing recipes' outputs in that order.
    type Output = (L::Output, R::Output);
}

impl<L: Mount, R: Mount> Mount for CapturedSplitPaneRecipe<L, R> {
    /// The installed SplitPane handle paired with the ordered leading/trailing outputs.
    type Output = (WidgetHandle<SplitPane>, (L::Output, R::Output));
}

impl<L: Mount, R: Mount> private::Sealed for SplitPaneRecipe<L, R> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        private::install_split_pane(&mut cx, self)
    }
}

impl<L: Mount, R: Mount> private::Sealed for CapturedSplitPaneRecipe<L, R> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = self.recipe.install(cx.reborrow())?;
        private::capture::<SplitPane, _>(&mut cx, installed)
    }
}

/// A consumed ordinary modal card with one real body subtree (HAL408 section 14).
/// It supplies the existing appearance/layout; the Screen/modal owner still
/// opens, dismisses and restores focus. Mount returns only the body's output.
pub struct ModalFrameRecipe<R: Mount> {
    title:  String,
    body:   R,
    icon:   Option<IconId>,
    params: Option<FlexParams>,
}

/// Prepare a shared modal card, returning only the body's exact owned output.
///
/// ```
/// use halcyon::core::{composition::{modal_frame, mount, widget}, icon::IconId, widget_tree::WidgetTree};
/// use halcyon::widgets::{flex::Flex, text_field::TextField};
/// let mut tree = WidgetTree::new();
/// let parent = tree.create_root(Box::new(Flex::column()), None, 0);
/// let name = mount(&mut tree, parent,
///     modal_frame("New item", widget(TextField::new()).capture()).with_header_icon(IconId::PLUS))?;
/// tree.read_widget(&name, |_| ())?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn modal_frame<R: Mount>(title: impl Into<String>, body: R) -> ModalFrameRecipe<R> {
    ModalFrameRecipe {
        title: title.into(),
        body,
        icon: None,
        params: None,
    }
}

impl<R: Mount> ModalFrameRecipe<R> {
    /// Stores the header `icon` for the ModalFrame created at installation.
    pub fn with_header_icon(mut self, icon: IconId) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Replaces only the modal-card root's parent-placement parameters.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }
}

impl<R: Mount> Mount for ModalFrameRecipe<R> {
    /// Exactly the body recipe's `R::Output`; the frame is not implicitly captured.
    type Output = R::Output;
}

impl<R: Mount> private::Sealed for ModalFrameRecipe<R> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let host = private::insert(&mut cx, ModalFrame::new(self.title, self.icon), self.params, 0);
        match self.body.install(private::Install::ordinary(cx.tree, host)) {
            Ok(body) => {
                // NOTE: Fresh construction owns the host and its complete one-member child group.
                cx.tree
                    .set_control_subtree_order(host, &[body.node], ControlSubtreePlacement::Main { z_index: 16 })
                    .expect("HAL-408: fresh modal-frame body order");

                Ok(private::Installed {
                    node:   host,
                    output: body.output,
                })
            }
            Err(error) => {
                cx.tree.remove_node(host);
                Err(error)
            }
        }
    }
}

impl<W: Widget> WidgetRecipe<W> {
    /// Set existing sibling placement; the last value wins. This is not a
    /// renderer layer or geometry assignment. Capture preserves this value.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.z_order = z_order;
        self
    }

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
    /// Set existing sibling z_order, preserving capture and FlexParams.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.recipe.z_order = z_order;
        self
    }

    /// Apply existing tree-owned FlexParams after ordinary installation.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.recipe.params = Some(params);
        self
    }
}

impl<C: Children> FlexRecipe<C> {
    /// Set existing sibling placement; capture preserves the last value.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.z_order = z_order;
        self
    }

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
    /// Set existing sibling z_order, preserving capture and FlexParams.
    pub fn with_z_order(mut self, z_order: i16) -> Self {
        self.recipe.z_order = z_order;
        self
    }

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
    /// Installation was requested during Layout or Paint, before parent lookup or insertion.
    WrongPhase,

    /// The supplied immediate parent is absent from the current tree.
    ParentMissing {
        /// The recyclable parent slot that was absent at admission.
        parent: NodeId,
    },

    /// Carries a checked capture failure after cleanup of the newly installed candidate.
    Access(WidgetAccessError),

    /// Carries an ordinary closed-group wiring refusal after candidate cleanup.
    Order(crate::core::widget_tree::ControlSubtreeOrderError),
}

impl fmt::Display for MountError {
    /// Formats the phase refusal, missing parent ID or wrapped capture error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongPhase => f.write_str("cannot mount during Layout or Paint"),
            Self::ParentMissing { parent } => write!(f, "mount parent {parent:?} is absent"),
            Self::Access(error) => write!(f, "mount capture failed: {error}"),
            Self::Order(error) => write!(f, "mount subtree order failed: {error}"),
        }
    }
}

impl std::error::Error for MountError {
    /// Returns the wrapped access error for `Access`, and `None` for admission refusals.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Access(error) => Some(error),
            Self::Order(error) => Some(error),
            _ => None,
        }
    }
}

fn check_mount_phase() -> Result<(), MountError> {
    if crate::core::rect_authority::is_layout_authority_active() || crate::core::rect_authority::is_paint_phase_active() {
        return Err(MountError::WrongPhase);
    }
    Ok(())
}

fn check_mount_admission(tree: &WidgetTree, parent: NodeId) -> Result<(), MountError> {
    // Preserve admission order: refuse Layout/Paint before consulting the parent.
    // The supplied slot is then checked for current existence, not durable identity.
    check_mount_phase()?;

    if tree.node(parent).is_none() {
        return Err(MountError::ParentMissing { parent });
    }
    Ok(())
}

/// Consume a recipe beneath the immediate current parent.
///
/// Refuses Layout/Paint first, then an absent parent, before any installation.
/// The caller retains existing structural/required-role obligations; a NodeId
/// is not a durable identity. Resolve a retained handle immediately before use.
/// On a returned capture/child error, ordinary removal retires exactly this
/// candidate and its descendants. Existing siblings remain installed.
pub fn mount<R: Mount>(tree: &mut WidgetTree, parent: NodeId, recipe: R) -> Result<R::Output, MountError> {
    check_mount_admission(tree, parent)?;
    recipe.install(private::Install::ordinary(tree, parent)).map(|installed| installed.output)
}

/// Retire an ordinary mounted Flex subtree under HAL-408 section 27.
///
/// The existing structural owner must call at its lawful boundary. A retained
/// handle or its drop grants no removal, required-role or application-resource
/// authority. Checked mutation access precedes ordinary subtree retirement.
pub fn remove_mounted_flex(tree: &mut WidgetTree, root: &WidgetHandle<Flex>) -> Result<(), WidgetAccessError> {
    let node = tree.resolve_widget_for_mutation(root)?;
    tree.remove_node(node);
    Ok(())
}

/// Installs an ordinary Flex, then runs `body` synchronously with a temporary
/// scope for that actual root and its checked handle (HAL408 section 25).
/// The body returns application-defined `O`; no additional root handle is returned.
///
/// # Errors
///
/// Layout/Paint and missing-parent admission precede installation and the body.
/// Mount refusals convert through `E::from`. A returned body error is preserved
/// and ordinary removal retires this candidate root and its descendants. Handled
/// child errors may be recovered inside the scope. Panics and arbitrary external
/// effects are not caught or rolled back.
pub fn try_mount_flex<O, E>(
    tree: &mut WidgetTree,
    parent: NodeId,
    layout: Flex,
    body: impl FnOnce(&mut MountScope<'_>, WidgetHandle<Flex>) -> Result<O, E>,
) -> Result<O, E>
where
    E: From<MountError>,
{
    check_mount_admission(tree, parent).map_err(E::from)?;
    install_fallible_flex(tree, parent, layout, body)
}

/// Construct beneath the exact live Flex under HAL-408 section 26.
///
/// Layout/Paint refusal precedes checked parent access, and both precede the
/// body. Candidate cleanup and application-owned results match [`try_mount_flex`].
/// The caller still owns the lawful structural boundary and child placement.
pub fn try_mount_flex_under<O, E>(
    tree: &mut WidgetTree,
    parent: &WidgetHandle<Flex>,
    layout: Flex,
    body: impl FnOnce(&mut MountScope<'_>, WidgetHandle<Flex>) -> Result<O, E>,
) -> Result<O, E>
where
    E: From<MountError> + From<WidgetAccessError>,
{
    check_mount_phase().map_err(E::from)?;
    let parent = tree.resolve_widget(parent).map_err(E::from)?;
    install_fallible_flex(tree, parent, layout, body)
}

fn install_fallible_flex<O, E>(
    tree: &mut WidgetTree,
    parent: NodeId,
    layout: Flex,
    body: impl FnOnce(&mut MountScope<'_>, WidgetHandle<Flex>) -> Result<O, E>,
) -> Result<O, E>
where
    E: From<MountError>,
{
    let installed = private::Sealed::install(flex(layout, ()).capture(), private::Install::ordinary(tree, parent)).map_err(E::from)?;

    // The body sees the actual installed root only after checked capture.
    let result = body(&mut MountScope { tree, parent: installed.node }, installed.output.0);

    if result.is_err() {
        tree.remove_node(installed.node);
    }

    result
}

/// A checked replacement refusal under HAL-408 section 24.
#[derive(Debug, PartialEq, Eq)]
pub enum ReplaceError {
    /// An original owner, slot or previous-mount handle failed checked resolution.
    Access(WidgetAccessError),

    /// The qualified owner/slot/child relationships do not form the required single-child slot.
    InvalidSlot,

    /// Phase admission or installation of the replacement candidate was refused.
    Mount(MountError),
}

impl fmt::Display for ReplaceError {
    /// Formats the access, invalid-slot or underlying candidate-installation refusal.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Access(error) => write!(f, "replacement access failed: {error}"),
            Self::InvalidSlot => f.write_str("replacement requires an ordinary single-child Flex beneath its owner"),
            Self::Mount(error) => write!(f, "replacement installation failed: {error}"),
        }
    }
}

impl std::error::Error for ReplaceError {
    /// Returns the wrapped access or mount error; `InvalidSlot` has no source.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Access(error) => Some(error),
            Self::Mount(error) => Some(error),
            Self::InvalidSlot => None,
        }
    }
}

/// Replace the only child of an ordinary retained Flex through its structural owner.
///
/// HAL-408 section 24 and HAL-407 require exact owner, slot and previous mounts.
/// Layout/Paint refusal precedes resolution and installation; the caller still
/// owns the lawful post-route boundary and any required-role restrictions.
/// The previous subtree remains installed until the ordinary recipe succeeds
/// and the same relationships are requalified. Refusal cleans only the candidate;
/// success retires the previous subtree and returns the recipe's owned output,
/// whether or not its root was captured. No widget state or focus is transferred.
pub fn replace_single_child<P: Widget, W: Widget, R: Mount>(
    tree: &mut WidgetTree,
    owner: &WidgetHandle<P>,
    slot: &WidgetHandle<Flex>,
    previous: &WidgetHandle<W>,
    recipe: R,
) -> Result<R::Output, ReplaceError> {
    if crate::core::rect_authority::is_layout_authority_active() || crate::core::rect_authority::is_paint_phase_active() {
        return Err(ReplaceError::Mount(MountError::WrongPhase));
    }

    // Re-resolve the original handles after mounting; recyclable slots alone are insufficient.
    let qualify = |tree: &WidgetTree| {
        let owner = tree.resolve_widget(owner).map_err(ReplaceError::Access)?;
        let slot = tree.resolve_widget(slot).map_err(ReplaceError::Access)?;
        let previous = tree.resolve_widget(previous).map_err(ReplaceError::Access)?;

        if tree.parent(slot) != Some(owner) || tree.parent(previous) != Some(slot) {
            return Err(ReplaceError::InvalidSlot);
        }

        Ok((slot, previous))
    };
    let (slot_node, previous_node) = qualify(tree)?;

    if tree.children(slot_node) != [previous_node] {
        return Err(ReplaceError::InvalidSlot);
    }

    let installed = recipe.install(private::Install::ordinary(tree, slot_node)).map_err(ReplaceError::Mount)?;

    let commit = qualify(tree).and_then(|(slot, previous)| {
        if slot != slot_node || previous != previous_node || tree.parent(installed.node) != Some(slot) || tree.children(slot) != [previous, installed.node] {
            return Err(ReplaceError::InvalidSlot);
        }
        Ok(previous)
    });

    match commit {
        Ok(previous) => {
            tree.remove_node(previous);
            Ok(installed.output)
        }
        Err(error) => {
            tree.remove_node(installed.node);
            Err(error)
        }
    }
}

// Neither the installer nor an installed-root result can be constructed or
// obtained by external callers. The sealed lowering has no unchecked public
// entry point; all ordinary use goes through the checked composition operations.
mod private {
    use super::*;

    enum Root<'a> {
        Ordinary,
        Reserved(&'a mut Option<ReservedCompositionRoot>),
    }

    pub struct Install<'a> {
        pub(super) tree:   &'a mut WidgetTree,
        pub(super) parent: NodeId,
        root:              Root<'a>,
    }

    impl<'a> Install<'a> {
        pub(super) fn ordinary(tree: &'a mut WidgetTree, parent: NodeId) -> Self {
            Self {
                tree,
                parent,
                root: Root::Ordinary,
            }
        }

        pub(super) fn reserved(tree: &'a mut WidgetTree, parent: NodeId, root: &'a mut Option<ReservedCompositionRoot>) -> Self {
            Self {
                tree,
                parent,
                root: Root::Reserved(root),
            }
        }

        pub(super) fn reborrow(&mut self) -> Install<'_> {
            let root = match &mut self.root {
                Root::Ordinary => Root::Ordinary,
                Root::Reserved(slot) => Root::Reserved(slot),
            };

            Install {
                tree: self.tree,
                parent: self.parent,
                root,
            }
        }
    }

    pub struct Installed<O> {
        pub(super) node:   NodeId,
        pub(super) output: O,
    }

    pub trait Sealed: Sized {
        fn install(self, cx: Install<'_>) -> Result<Installed<<Self as Mount>::Output>, MountError>
        where
            Self: Mount;
    }

    pub trait SealedChildren: Sized {
        fn install_children(self, cx: Install<'_>) -> Result<<Self as Children>::Output, MountError>
        where
            Self: Children;
    }

    pub(super) fn insert<W: Widget>(cx: &mut Install<'_>, widget: W, params: Option<FlexParams>, z_order: i16) -> NodeId {
        let widget = Box::new(widget);
        let node = match &mut cx.root {
            Root::Ordinary => cx.tree.add_child(cx.parent, widget, None, z_order),
            Root::Reserved(slot) => {
                let root = slot.take().expect("HAL-408: reserved composition root already consumed");
                cx.tree.add_child_in_composition_root(cx.parent, root, widget, z_order)
            }
        };

        if let Some(params) = params {
            cx.tree.set_flex(node, params);
        }

        node
    }

    pub(super) fn capture<W: Widget, O>(cx: &mut Install<'_>, installed: Installed<O>) -> Result<Installed<(WidgetHandle<W>, O)>, MountError> {
        match cx.tree.widget_handle::<W>(installed.node) {
            Ok(handle) => Ok(Installed {
                node:   installed.node,
                output: (handle, installed.output),
            }),
            Err(error) => {
                cx.tree.remove_node(installed.node);
                Err(MountError::Access(error))
            }
        }
    }

    pub(super) fn install_split_pane<L: Mount, R: Mount>(
        cx: &mut Install<'_>,
        recipe: SplitPaneRecipe<L, R>,
    ) -> Result<Installed<(L::Output, R::Output)>, MountError> {
        let leading_root = cx.tree.reserve_composition_root();
        let trailing_root = cx.tree.reserve_composition_root();
        let leading_id = leading_root.node_id();
        let trailing_id = trailing_root.node_id();
        let mut leading_slot = Some(leading_root);
        let mut trailing_slot = Some(trailing_root);

        let mut split = match recipe.axis {
            Axis::Horizontal => SplitPane::horizontal(leading_id, trailing_id),
            Axis::Vertical => SplitPane::vertical(leading_id, trailing_id),
        };
        // Apply the authored reset before any independently validated preference pair.
        if let Some(ratio) = recipe.initial_ratio {
            split = split.initial_ratio(ratio);
        }

        if let Some(ratios) = recipe.preferred_ratios {
            split = split.with_preferred_ratios(ratios);
        }

        if let Some(min) = recipe.leading_min {
            split = split.leading_min(min);
        }

        if let Some(min) = recipe.trailing_min {
            split = split.trailing_min(min);
        }

        if let Some(policy) = recipe.interaction_policy {
            split = split.with_interaction_policy(policy);
        }

        if let Some(compact) = recipe.compact_gutter {
            split = split.with_compact_gutter(compact);
        }

        if let Some(callback) = recipe.on_ratio_changed {
            split.on_ratio_changed = Some(callback);
        }

        let host = insert(cx, split, recipe.params, recipe.z_order);
        let panels = (|| {
            let leading = recipe.leading.install(Install::reserved(cx.tree, host, &mut leading_slot))?;
            let trailing = recipe.trailing.install(Install::reserved(cx.tree, host, &mut trailing_slot))?;

            assert_ne!(leading_id, trailing_id);
            assert_eq!(leading.node, leading_id);
            assert_eq!(trailing.node, trailing_id);
            assert_eq!(cx.tree.parent(leading_id), Some(host));
            assert_eq!(cx.tree.parent(trailing_id), Some(host));
            assert_eq!(cx.tree.children(host), [leading_id, trailing_id]);
            Ok((leading.output, trailing.output))
        })();

        if panels.is_err() {
            cx.tree.remove_node(host);
            for root in [leading_slot, trailing_slot].into_iter().flatten() {
                cx.tree.release_composition_root(root);
            }
        }

        panels.map(|output| Installed { node: host, output })
    }

    pub(super) fn install_list_view<S: DataSource + 'static>(cx: &mut Install<'_>, recipe: ListViewRecipe<S>) -> Installed<NodeId> {
        let mut list = recipe.list;
        let link = HorizontalScrollLink::new();
        let freeze = Rc::new(Cell::new(false));
        list.set_horizontal_scroll_link(link.clone(), Rc::clone(&freeze));
        let scroll = list
            .take_body_scroll_area()
            .enable_horizontal_scrollbar(recipe.horizontal_scrollbar)
            .with_horizontal_scroll_link(link)
            .with_horizontal_freeze(freeze);
        let body = list.create_body_widget();
        let footer = list.create_footer_widget();
        let root = insert(cx, list, recipe.params, recipe.z_order);
        let scroll = insert(&mut Install::ordinary(cx.tree, root), scroll, None, 0);
        let body = insert(&mut Install::ordinary(cx.tree, scroll), body, None, 0);
        insert(&mut Install::ordinary(cx.tree, root), footer, None, 0);
        cx.tree
            .node_mut(scroll)
            .expect("new ListView ScrollArea")
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .expect("ListView ScrollArea type")
            .wire_content(body);

        Installed { node: root, output: body }
    }

    pub(super) fn install_tree_view(cx: &mut Install<'_>, recipe: TreeViewRecipe) -> Installed<NodeId> {
        let mut tree_view = recipe.tree;
        let scroll = ScrollArea::new_unwired()
            .enable_horizontal_scrollbar(recipe.horizontal_scrollbar)
            .with_horizontal_scroll_link(tree_view.horizontal_scroll_link())
            .with_horizontal_freeze(tree_view.horizontal_scroll_freeze())
            .with_content_owned_vertical_translation();
        let body = tree_view.create_body_widget();
        let footer = tree_view.create_footer_widget();
        let root = insert(cx, tree_view, recipe.params, recipe.z_order);
        let scroll = insert(&mut Install::ordinary(cx.tree, root), scroll, None, 0);
        let body = insert(&mut Install::ordinary(cx.tree, scroll), body, None, 0);
        insert(&mut Install::ordinary(cx.tree, root), footer, None, 0);
        cx.tree
            .node_mut(scroll)
            .expect("new TreeView ScrollArea")
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .expect("TreeView ScrollArea type")
            .wire_content(body);

        Installed { node: root, output: body }
    }

    pub(super) fn install_property_editor(cx: &mut Install<'_>, recipe: PropertyEditorRecipe) -> Installed<()> {
        let mut editor = recipe.editor;
        let scroll = ScrollArea::new_unwired().enable_horizontal_scrollbar(recipe.horizontal_scrollbar);
        let body = editor.create_body_widget();
        let footer = editor.has_footer_band().then(|| editor.create_footer_widget());

        let root = insert(cx, editor, recipe.params, recipe.z_order);
        let scroll = insert(&mut Install::ordinary(cx.tree, root), scroll, None, 0);
        let body = insert(&mut Install::ordinary(cx.tree, scroll), body, None, 0);
        if let Some(footer) = footer {
            insert(&mut Install::ordinary(cx.tree, root), footer, None, 0);
        }

        cx.tree
            .node_mut(scroll)
            .expect("new PropertyEditor ScrollArea")
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .expect("PropertyEditor ScrollArea type")
            .wire_content(body);

        Installed { node: root, output: () }
    }

    pub(super) fn install_console(cx: &mut Install<'_>, recipe: ConsoleRecipe) -> Installed<()> {
        let console = recipe.console;
        let body = console.create_body();
        let scroll = ScrollArea::new_unwired().enable_horizontal_scrollbar(console.uses_horizontal_scroll());

        let root = insert(cx, console, recipe.params, recipe.z_order);
        let scroll = insert(&mut Install::ordinary(cx.tree, root), scroll, None, 0);
        let body = insert(&mut Install::ordinary(cx.tree, scroll), body, None, 0);

        cx.tree
            .node_mut(scroll)
            .expect("new Console ScrollArea")
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .expect("Console ScrollArea type")
            .wire_content(body);
        cx.tree
            .node_mut(root)
            .expect("new Console host")
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<Console>()
            .expect("Console host type")
            .set_scroll_area(scroll);

        Installed { node: root, output: () }
    }
}

impl<W: Widget> Mount for WidgetRecipe<W> {
    /// Unit: this ordinary widget recipe requests no retained handle.
    type Output = ();
}

impl<W: Widget> Mount for CapturedWidgetRecipe<W> {
    /// The successfully installed `W`'s checked concrete-mount handle.
    type Output = WidgetHandle<W>;
}

impl<C: Children> Mount for FlexRecipe<C> {
    /// Exactly `C::Output`, retaining the children's ordered output shape.
    type Output = C::Output;
}

impl<C: Children> Mount for CapturedFlexRecipe<C> {
    /// The installed Flex handle paired with the unchanged `C::Output`.
    type Output = (WidgetHandle<Flex>, C::Output);
}

impl<R: Mount> Mount for FormFieldRecipe<R> {
    /// The supplied control recipe's exact `R::Output`; caption/help capture is not implicit.
    type Output = R::Output;
}

impl<R: Mount> Mount for FormFieldWithFeedbackRecipe<R> {
    /// The control's output paired with metadata for the explicitly requested error message.
    type Output = (R::Output, FormFieldFeedback);
}

impl<S: DataSource + 'static> Mount for ListViewRecipe<S> {
    /// Unit: the closed assembly installs without requesting host or body handles.
    type Output = ();
}

impl<S: DataSource + 'static> Mount for CapturedListViewRecipe<S> {
    /// Checked host/body identity metadata for the completely installed ListView assembly.
    type Output = ListViewMount<S>;
}

impl<S: DataSource + 'static> private::Sealed for ListViewRecipe<S> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = private::install_list_view(&mut cx, self);
        Ok(private::Installed {
            node:   installed.node,
            output: (),
        })
    }
}

impl<S: DataSource + 'static> private::Sealed for CapturedListViewRecipe<S> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = private::install_list_view(&mut cx, self.recipe);

        let output = cx.tree.widget_handle::<ListView<S>>(installed.node).and_then(|host| {
            cx.tree
                .widget_handle::<ListViewBody<S>>(installed.output)
                .map(|body| ListViewMount { host, body })
        });

        match output {
            Ok(output) => Ok(private::Installed { node: installed.node, output }),
            Err(error) => {
                // Remove the closed assembly as a whole, never its wired child.
                cx.tree.remove_node(installed.node);
                Err(MountError::Access(error))
            }
        }
    }
}

impl Mount for TreeViewRecipe {
    /// Unit: the closed TreeView assembly requests no public handle capture.
    type Output = ();
}

impl Mount for CapturedTreeViewRecipe {
    /// Only the completely installed TreeView host's checked handle.
    type Output = WidgetHandle<TreeView>;
}

impl Mount for CapturedTreeViewMountRecipe {
    /// Checked host/body identity metadata for the completely installed TreeView assembly.
    type Output = TreeViewMount;
}

impl private::Sealed for TreeViewRecipe {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = private::install_tree_view(&mut cx, self);
        Ok(private::Installed {
            node:   installed.node,
            output: (),
        })
    }
}

impl private::Sealed for CapturedTreeViewRecipe {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = private::install_tree_view(&mut cx, self.recipe);
        private::capture::<TreeView, _>(&mut cx, installed).map(|installed| private::Installed {
            node:   installed.node,
            output: installed.output.0,
        })
    }
}

impl private::Sealed for CapturedTreeViewMountRecipe {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = private::install_tree_view(&mut cx, self.recipe);

        let output = cx.tree.widget_handle::<TreeView>(installed.node).and_then(|host| {
            let body = cx.tree.widget_handle::<TreeViewBody>(installed.output)?;
            Ok(TreeViewMount { host, body })
        });

        match output {
            Ok(output) => Ok(private::Installed { node: installed.node, output }),
            Err(error) => {
                cx.tree.remove_node(installed.node);
                Err(MountError::Access(error))
            }
        }
    }
}

impl Mount for PropertyEditorRecipe {
    /// Unit: the closed editor assembly requests no host handle capture.
    type Output = ();
}

impl Mount for CapturedPropertyEditorRecipe {
    /// The completely installed PropertyEditor host's checked handle.
    type Output = WidgetHandle<PropertyEditor>;
}

impl private::Sealed for PropertyEditorRecipe {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        Ok(private::install_property_editor(&mut cx, self))
    }
}

impl private::Sealed for CapturedPropertyEditorRecipe {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = private::install_property_editor(&mut cx, self.recipe);
        private::capture::<PropertyEditor, _>(&mut cx, installed).map(|installed| private::Installed {
            node:   installed.node,
            output: installed.output.0,
        })
    }
}

impl Mount for ConsoleRecipe {
    /// Unit: the ordinary Console/ScrollArea/body assembly requests no host handle.
    type Output = ();
}

impl Mount for CapturedConsoleRecipe {
    /// The Console host's checked handle after both ordinary bindings are wired.
    type Output = WidgetHandle<Console>;
}

impl private::Sealed for ConsoleRecipe {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        Ok(private::install_console(&mut cx, self))
    }
}

impl private::Sealed for CapturedConsoleRecipe {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = private::install_console(&mut cx, self.recipe);
        private::capture::<Console, _>(&mut cx, installed).map(|installed| private::Installed {
            node:   installed.node,
            output: installed.output.0,
        })
    }
}

impl<W: Widget> private::Sealed for WidgetRecipe<W> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let node = private::insert(&mut cx, self.widget, self.params, self.z_order);
        Ok(private::Installed { node, output: () })
    }
}

impl<W: Widget> private::Sealed for CapturedWidgetRecipe<W> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = self.recipe.install(cx.reborrow())?;
        private::capture::<W, _>(&mut cx, installed).map(|installed| private::Installed {
            node:   installed.node,
            output: installed.output.0,
        })
    }
}

impl<C: Children> private::Sealed for FlexRecipe<C> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let node = private::insert(&mut cx, self.layout, self.params, self.z_order);

        match self.children.install_children(private::Install::ordinary(cx.tree, node)) {
            Ok(output) => Ok(private::Installed { node, output }),
            Err(error) => {
                cx.tree.remove_node(node);
                Err(error)
            }
        }
    }
}

fn install_form_field<R: Mount, O>(
    field: FormFieldRecipe<R>,
    feedback: impl FnOnce(&mut MountScope<'_>) -> Result<O, MountError>,
    cx: private::Install<'_>,
) -> Result<private::Installed<(R::Output, O)>, MountError> {
    let FormFieldRecipe {
        caption,
        control,
        help,
        layout,
        params,
    } = field;

    let mut recipe = flex(
        layout,
        build(|scope| {
            scope.mount(widget(Label::new(caption).with_form_caption()))?;
            let control = scope.mount(control)?;

            if let Some(help) = help.filter(|text| !text.is_empty()) {
                scope.mount(widget(TextBlock::new(help).with_form_message_role(FormFieldMessageRole::Help)))?;
            }

            let feedback = feedback(scope)?;
            Ok((control, feedback))
        }),
    );

    if let Some(params) = params {
        recipe = recipe.with_flex(params);
    }

    private::Sealed::install(recipe, cx)
}

impl<R: Mount> private::Sealed for FormFieldRecipe<R> {
    fn install(self, cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = install_form_field(self, |_| Ok(()), cx)?;
        Ok(private::Installed {
            node:   installed.node,
            output: installed.output.0,
        })
    }
}

impl<R: Mount> private::Sealed for FormFieldWithFeedbackRecipe<R> {
    fn install(self, cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let Self {
            field,
            initial_error,
            error_size,
        } = self;
        install_form_field(
            field,
            |scope| {
                let mut message = TextBlock::new(initial_error).with_form_message_role(FormFieldMessageRole::Error);
                if let Some(size) = error_size {
                    message = message.with_size(size);
                }

                let message = scope.mount(widget(message).capture())?;
                Ok(FormFieldFeedback { message })
            },
            cx,
        )
    }
}

impl<C: Children> private::Sealed for CapturedFlexRecipe<C> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let installed = self.recipe.install(cx.reborrow())?;
        private::capture::<Flex, _>(&mut cx, installed)
    }
}

impl Children for () {
    /// No children produce unit output.
    type Output = ();
}

impl<F, O> Children for BuildChildren<F, O>
where
    F: FnOnce(&mut MountScope<'_>) -> Result<O, MountError>,
{
    /// The application-defined `O` returned by the consumed construction closure.
    type Output = O;
}

impl<F, O> private::SealedChildren for BuildChildren<F, O>
where
    F: FnOnce(&mut MountScope<'_>) -> Result<O, MountError>,
{
    fn install_children(self, cx: private::Install<'_>) -> Result<<Self as Children>::Output, MountError> {
        (self.children)(&mut MountScope {
            tree:   cx.tree,
            parent: cx.parent,
        })
    }
}

impl private::SealedChildren for () {
    fn install_children(self, _: private::Install<'_>) -> Result<<Self as Children>::Output, MountError> {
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
                Ok(($($name.install(private::Install::ordinary(cx.tree, cx.parent))?.output,)+))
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

mod children;
pub use children::{ChildEditError, child_handles, clear_children, insert_child, move_child, remove_child, set_child_flex};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{
            layout::{Constraints, LayoutResult},
            math::Size,
            rect_authority::LayoutAuthorityGuard,
            widget::{LayoutContext, PaintContext, WidgetDowncast},
        },
        utils::id::WidgetInternalId,
        widgets::{button::Button, label::Label},
    };
    use std::{any::Any, collections::HashSet};

    #[test]
    fn modal_frame_returns_body_outputs_in_the_same_tree_and_retires_them_together() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let (body, (name, action)) = mount(
            &mut tree,
            root,
            modal_frame("New item", flex(Flex::column(), (widget(Label::new("Name")).capture(), widget(Button::with_text("Create")).capture())).capture())
                .with_header_icon(IconId::PLUS)
                .with_flex(FlexParams::flexible(1.0)),
        )
        .unwrap();
        let host = tree.children(root)[0];
        let body_node = tree.resolve_widget(&body).unwrap();

        assert!(tree.node(host).unwrap().widget().as_any().is::<ModalFrame>());
        assert_eq!(tree.children(host), [body_node]);
        assert_eq!(tree.children(body_node), [tree.resolve_widget(&name).unwrap(), tree.resolve_widget(&action).unwrap()]);
        assert_eq!(tree.node(host).unwrap().flex, FlexParams::flexible(1.0));
        assert_eq!(tree.node(body_node).unwrap().z_order, 0);
        assert!(!tree.node(host).unwrap().widget().focusable());

        tree.remove_node(host);
        assert_eq!(tree.resolve_widget(&body), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.resolve_widget(&name), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.resolve_widget(&action), Err(WidgetAccessError::RetiredMount));
        assert!(tree.children(root).is_empty());
    }

    struct Inconsistent(Label);
    impl WidgetDowncast for Inconsistent {
        fn as_any(&self) -> &dyn Any {
            &self.0
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            &mut self.0
        }
    }
    impl Widget for Inconsistent {
        fn id(&self) -> WidgetInternalId {
            self.0.id()
        }
        fn layout(&mut self, _: &mut LayoutContext, _: Constraints, _: &[NodeId]) -> LayoutResult {
            LayoutResult::fit(Size::new(0.0, 0.0))
        }
        fn paint(&self, _: &mut PaintContext, _: crate::core::math::RectF, _: &[NodeId]) {}
    }

    #[test]
    fn modal_frame_propagates_capture_failure_and_cleans_only_its_candidate_once() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let sibling = mount(&mut tree, root, widget(Label::new("existing")).capture()).unwrap();
        let mut earlier = None;
        let result = mount(
            &mut tree,
            root,
            modal_frame(
                "Candidate",
                flex(
                    Flex::column(),
                    build(|scope| {
                        earlier = Some(scope.mount(widget(Label::new("earlier")).capture())?);
                        scope.mount(widget(Inconsistent(Label::new("refused"))).capture())?;
                        Ok(())
                    }),
                ),
            ),
        );

        assert!(matches!(result, Err(MountError::Access(WidgetAccessError::TypeMismatch { .. }))));
        assert_eq!(tree.resolve_widget(&earlier.unwrap()), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.children(root), [tree.resolve_widget(&sibling).unwrap()]);
        let removed = tree.drain_pending_removals();
        assert_eq!(removed.len(), 4, "frame, body Flex, prior leaf and failed leaf");
        assert_eq!(removed.iter().collect::<HashSet<_>>().len(), 4);
        let mut live = 0;
        tree.for_each_node_in_stable_order(|_| live += 1);
        assert_eq!(live, 2, "only the original root and sibling remain");
    }

    #[test]
    fn modal_frame_uses_the_existing_phase_and_parent_admission_before_installation() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let missing = NodeId(usize::MAX);
        let before = tree.structure_generation();
        {
            let _phase = LayoutAuthorityGuard::enter();
            assert!(matches!(mount(&mut tree, missing, modal_frame("Denied", widget(Label::new("body")))), Err(MountError::WrongPhase)));
        }
        assert!(
            matches!(mount(&mut tree, missing, modal_frame("Missing", widget(Label::new("body")))), Err(MountError::ParentMissing { parent }) if parent == missing)
        );
        assert_eq!(tree.structure_generation(), before);
        assert!(tree.children(root).is_empty());
    }
}
