//! HAL422 local retained bar composition and occurrence-qualified customization.
//!
//! Catalogs resolve authored order and preferences without consulting live mounts.
//! Applications accept proposals, protect drafts and publish preferences with their
//! retained projection. Controls, group lifetimes and the HAL415 popup retain their
//! existing owners; no persistence or reactive observer is installed.
use super::{
    Children, Mount, MountError, MountScope, PopoverHandle, PopoverOpenError, PopoverStatus, build, check_mount_phase, flex, mount, open_popover, panel,
    private, scroll_area, toolbar, toolbar_group, widget,
};
use crate::{
    core::{
        app::AppContext,
        layout::{Alignment, Axis, EdgeInsets, FlexParams, Padding},
        paint::Color,
        widget_tree::{NodeId, WidgetAccessError, WidgetHandle, WidgetTree},
    },
    widgets::{
        button::Button,
        checkbox::Checkbox,
        flex::Flex,
        label::Label,
        toolbar::{Toolbar, ToolbarGroup},
    },
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{BTreeMap, HashSet, VecDeque},
    rc::Rc,
};

/// A raw presentation identity local to one explicitly owned bar.
/// It is not a command, mount handle or authority for another bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BarItemId(
    /// The caller-chosen bar-local numeric identity; uniqueness is checked by the consuming catalog or recipe.
    pub u64,
);

/// Authored membership policy, independent of action availability and runtime width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarItemAdmission {
    /// Always included by catalog resolution; saved visibility overrides do not hide it.
    Required,

    /// Resolved from an offered item's saved override, or its authored default when absent.
    Optional {
        /// Visibility used when no override exists for this currently offered optional item.
        default_visible: bool,
    },
}

/// One named bar presentation in authored order.
/// Public fields describe a value; a checked `BarCatalog` validates identity uniqueness and nonblank names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarCatalogEntry {
    /// The stable bar-local presentation identity.
    pub id: BarItemId,

    /// The customization label, retained verbatim after nonblank validation.
    pub name: String,

    /// Required or optional membership, separate from the represented control's enabled state.
    pub admission: BarItemAdmission,
}

/// Application-owned visibility overrides, including keys absent from the current catalog.
/// Default is an empty map. This value provides no storage, observation or automatic live projection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BarPreferences {
    overrides: BTreeMap<BarItemId, bool>,
}

impl BarPreferences {
    /// Stores the supplied map unchanged, including unknown and required-item keys.
    /// Current catalog resolution decides which overrides affect live optional items.
    pub fn new(overrides: BTreeMap<BarItemId, bool>) -> Self {
        Self { overrides }
    }

    /// Borrows the saved map, including identities not offered by the current catalog.
    pub fn overrides(&self) -> &BTreeMap<BarItemId, bool> {
        &self.overrides
    }
}

/// A requested local preference edit, not an accepted preference or live projection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarCustomizationIntent {
    /// Requests visibility for one currently offered optional presentation.
    SetVisible {
        /// The bar-local presentation to edit, not a command or mounted-control identity.
        item: BarItemId,

        /// The requested visibility; acceptance and live projection remain application-owned.
        visible: bool,
    },

    /// Requests removal of overrides for currently offered optional items only; unknown keys remain.
    RestoreDefaults,
}

/// A catalog, request, preparation, topology or popup-opening refusal.
/// These errors do not imply that arbitrary callback or external effects were rolled back.
#[derive(Debug, thiserror::Error)]
pub enum BarCustomizationError {
    /// A catalog or supplied current/desired item set repeats a bar-local identity.
    #[error("duplicate bar item {0:?}")]
    DuplicateItem(BarItemId),

    /// A catalog entry has a whitespace-only name.
    #[error("bar item {0:?} has no name")]
    EmptyName(BarItemId),

    /// A pure visibility proposal targets a missing or required catalog entry.
    #[error("bar item {0:?} is not offered for customization")]
    NotOptional(BarItemId),

    /// The original trigger, offered catalog snapshot or popup/control admission no longer qualifies.
    #[error("the original bar customization request is no longer admitted")]
    StaleRequest,

    /// A retained group lost its exact direct children, or an item was requested across groups.
    #[error("bar group no longer owns its exact direct children")]
    InvalidTopology,

    /// The application's removal guard refused retirement of this presentation.
    #[error("removing bar item {0:?} would discard a live draft")]
    LiveDraft(BarItemId),

    /// An application-supplied preparation refusal with its owned explanation.
    #[error("bar item preparation refused: {0}")]
    Preparation(String),

    /// Opening received a nonfinite or nonpositive width or maximum height.
    #[error("customization width and height must be finite and positive")]
    InvalidBounds,

    /// Ordinary phase admission or candidate installation was refused.
    #[error(transparent)]
    Mount(#[from] MountError),

    /// Checked resolution or access to an original mount was refused.
    #[error(transparent)]
    Access(#[from] WidgetAccessError),

    /// The existing anchored-popover owner refused opening.
    #[error(transparent)]
    Open(#[from] PopoverOpenError),
}

/// A validated ordered catalog, independent of geometry, current mounts and command enablement.
/// Required/default/override resolution is pure; application preferences and their publication remain external.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarCatalog {
    entries: Vec<BarCatalogEntry>,
}

impl BarCatalog {
    /// Validates unique identities and nonblank names in supplied order, then stores entries unchanged.
    /// An empty catalog is allowed. No controls or saved preferences are created.
    ///
    /// # Errors
    ///
    /// For each entry, duplicate identity refusal precedes blank-name refusal.
    pub fn new(entries: Vec<BarCatalogEntry>) -> Result<Self, BarCustomizationError> {
        let mut ids = HashSet::with_capacity(entries.len());
        for entry in &entries {
            if !ids.insert(entry.id) {
                return Err(BarCustomizationError::DuplicateItem(entry.id));
            }

            if entry.name.trim().is_empty() {
                return Err(BarCustomizationError::EmptyName(entry.id));
            }
        }

        Ok(Self { entries })
    }

    /// Borrows the validated entries in authored order without consulting mounts or preferences.
    pub fn entries(&self) -> &[BarCatalogEntry] {
        &self.entries
    }

    fn visible(entry: &BarCatalogEntry, preferences: &BarPreferences) -> bool {
        match entry.admission {
            BarItemAdmission::Required => true,
            BarItemAdmission::Optional { default_visible } => preferences.overrides.get(&entry.id).copied().unwrap_or(default_visible),
        }
    }

    /// Returns visible offered IDs in authored order without changing preferences.
    /// Required items always remain; optional items use saved overrides or authored defaults.
    /// Unknown saved keys produce no live item and remain in the saved map.
    pub fn resolve(&self, preferences: &BarPreferences) -> Vec<BarItemId> {
        self.entries
            .iter()
            .filter(|entry| Self::visible(entry, preferences))
            .map(|entry| entry.id)
            .collect()
    }

    /// Prepares a preference value without publishing it or consulting mounts.
    /// `SetVisible` returns `None` when effective visibility already matches. Restore Defaults
    /// removes overrides for currently offered optional entries, preserving unknown/required
    /// keys; it returns `None` only when the stored map is unchanged.
    ///
    /// # Errors
    ///
    /// Returns `NotOptional` for a missing or required SetVisible target. The caller still
    /// owns request qualification, draft refusal and accepted preference/live publication.
    pub fn propose(&self, preferences: &BarPreferences, intent: BarCustomizationIntent) -> Result<Option<BarPreferences>, BarCustomizationError> {
        let mut proposed = preferences.clone();
        match intent {
            BarCustomizationIntent::SetVisible { item, visible } => {
                let entry = self
                    .entries
                    .iter()
                    .find(|entry| entry.id == item)
                    .filter(|entry| matches!(entry.admission, BarItemAdmission::Optional { .. }))
                    .ok_or(BarCustomizationError::NotOptional(item))?;

                if Self::visible(entry, preferences) == visible {
                    return Ok(None);
                }

                proposed.overrides.insert(item, visible);
            }
            BarCustomizationIntent::RestoreDefaults => {
                for entry in &self.entries {
                    if matches!(entry.admission, BarItemAdmission::Optional { .. }) {
                        proposed.overrides.remove(&entry.id);
                    }
                }
            }
        }

        Ok((proposed != *preferences).then_some(proposed))
    }
}

/// One retained ordered group with application-defined item outputs.
/// Each item has an ordinary ToolbarGroup root. Dropping this metadata does not
/// automatically unmount widgets; the tree and application keep their existing owners.
pub struct MountedBarItems<T> {
    root:  WidgetHandle<Flex>,
    items: Vec<BarItem<T>>,
}

struct BarItem<T> {
    id:     BarItemId,
    root:   WidgetHandle<ToolbarGroup>,
    output: T,
}

impl<T> MountedBarItems<T> {
    /// Borrows the original Flex group handle; it does not resolve its current mount.
    pub fn root(&self) -> &WidgetHandle<Flex> {
        &self.root
    }

    /// Iterates the stored live item identities in current group order.
    pub fn ids(&self) -> impl Iterator<Item = BarItemId> + '_ {
        self.items.iter().map(|item| item.id)
    }

    /// Borrows the stored output for `id`, or returns `None`, without admitting its mounts or domain actions.
    pub fn get(&self, id: BarItemId) -> Option<&T> {
        self.items.iter().find(|item| item.id == id).map(|item| &item.output)
    }

    /// Borrows the item's original ToolbarGroup handle, or returns `None`; no successor lookup occurs.
    pub fn item_root(&self, id: BarItemId) -> Option<&WidgetHandle<ToolbarGroup>> {
        self.items.iter().find(|item| item.id == id).map(|item| &item.root)
    }

    fn qualify(&self, tree: &WidgetTree) -> Result<(NodeId, Vec<NodeId>), BarCustomizationError> {
        let parent = tree.resolve_widget(&self.root)?;
        let children = self.items.iter().map(|item| tree.resolve_widget(&item.root)).collect::<Result<Vec<_>, _>>()?;

        if tree.children(parent) != children {
            return Err(BarCustomizationError::InvalidTopology);
        }

        Ok((parent, children))
    }
}

/// A consumed ordered-group recipe whose factory creates real item subtrees.
/// It retains the supplied Flex, desired IDs and application factory until mounting.
pub struct BarItemsRecipe<F, T> {
    layout:  Flex,
    visible: Vec<BarItemId>,
    factory: F,
    params:  Option<FlexParams>,
    output:  std::marker::PhantomData<fn() -> T>,
}

/// Prepares real item recipes in supplied order, usually from a catalog's resolved IDs.
/// The factory runs during mounting inside each item's ordinary ToolbarGroup scope.
/// Unlisted items get no child or input target. This constructor does not consult a
/// catalog, mount nodes or invoke the factory.
///
/// # Errors
///
/// Rejects duplicate supplied IDs before returning the recipe.
pub fn bar_items<F, T>(layout: Flex, visible: Vec<BarItemId>, factory: F) -> Result<BarItemsRecipe<F, T>, BarCustomizationError>
where
    F: FnMut(BarItemId, &mut MountScope<'_>) -> Result<T, MountError>,
{
    unique_ids(visible.iter().copied())?;
    Ok(BarItemsRecipe {
        layout,
        visible,
        factory,
        params: None,
        output: std::marker::PhantomData,
    })
}

fn unique_ids(ids: impl IntoIterator<Item = BarItemId>) -> Result<(), BarCustomizationError> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(BarCustomizationError::DuplicateItem(id));
        }
    }

    Ok(())
}

impl<F, T> BarItemsRecipe<F, T> {
    /// Replaces parent-placement parameters for the outer group root.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }
}

fn item_recipe<T>(
    id: BarItemId,
    factory: &mut impl FnMut(BarItemId, &mut MountScope<'_>) -> Result<T, MountError>,
) -> impl Mount<Output = (WidgetHandle<ToolbarGroup>, T)> {
    // The existing ToolbarGroup measures explicitly bounded editor children
    // in their authored slots and preserves the item's actual natural extent.
    toolbar_group(ToolbarGroup::with_axis(Axis::Horizontal), build(move |scope| factory(id, scope)))
        .with_flex(FlexParams::new(0.0, 0.0, 0.0))
        .capture()
}

impl<F, T> Mount for BarItemsRecipe<F, T>
where
    F: FnMut(BarItemId, &mut MountScope<'_>) -> Result<T, MountError>,
{
    /// The installed Flex group, each item root and the factory's exact application-defined `T` outputs.
    type Output = MountedBarItems<T>;
}

impl<F, T> private::Sealed for BarItemsRecipe<F, T>
where
    F: FnMut(BarItemId, &mut MountScope<'_>) -> Result<T, MountError>,
{
    fn install(mut self, cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let mut recipe = flex(
            self.layout,
            build(|scope| {
                let mut items = Vec::with_capacity(self.visible.len());
                for id in self.visible {
                    let (root, output) = scope.mount(item_recipe(id, &mut self.factory))?;
                    items.push(BarItem { id, root, output });
                }

                Ok(items)
            }),
        );

        if let Some(params) = self.params {
            recipe = recipe.with_flex(params);
        }

        let installed = recipe.capture().install(cx)?;
        let (root, items) = installed.output;

        Ok(private::Installed {
            node:   installed.node,
            output: MountedBarItems { root, items },
        })
    }
}

/// Synchronously projects desired IDs/order across the supplied retained local groups.
/// Reuses the checked preparation/publication path of [`reconcile_bar_items_with`]
/// with a successful unit companion. `can_remove` guards removed items; `factory`
/// builds new exposures and `prepare` qualifies their outputs before any old retirement.
/// Returns whether group identity/order changed. Publish saved preferences only after success.
///
/// # Errors
///
/// Propagates phase, identity, topology, live-draft and candidate preparation refusals.
/// Only new candidates are cleaned on returned preparation failure; arbitrary callback
/// or external effects are not rolled back.
pub fn reconcile_bar_items<T>(
    tree: &mut WidgetTree,
    groups: &mut [(&mut MountedBarItems<T>, &[BarItemId])],
    can_remove: impl FnMut(&WidgetTree, BarItemId, &T) -> bool,
    factory: impl FnMut(BarItemId, &mut MountScope<'_>) -> Result<T, MountError>,
    prepare: impl FnMut(&mut WidgetTree, BarItemId, &T) -> Result<(), BarCustomizationError>,
) -> Result<bool, BarCustomizationError> {
    reconcile_bar_items_with(tree, groups, can_remove, factory, prepare, |_| Ok(())).map(|(changed, ())| changed)
}

/// Projects desired IDs/order and runs one synchronous disjoint companion preparation.
/// Current and desired IDs must each be unique across all supplied groups. Moving an
/// existing ID between groups is refused. Original roots/direct-child order qualify
/// before candidates are built; removal guards run before any old item retires.
///
/// After new item factories, `prepare` calls and complete child-order qualification,
/// `after_bar_prepared` runs exactly once, including when groups are unchanged. An
/// earlier refusal does not invoke it. It may prepare only its own disjoint ordinary
/// branch: it must not alter qualified bars, run layout/input, invoke unrelated
/// callbacks or publish external effects. It owns cleanup of its own candidates on error.
///
/// Success publishes group order, retains unchanged item mounts and retires only removed
/// items, returning `(changed, companion_output)`. The caller owns simultaneous accepted
/// preference publication. No callback borrow, plan or second tree authority is returned.
///
/// # Errors
///
/// Phase admission, duplicate sets, changed topology, cross-group moves, live-draft guards
/// and factory/preparation/companion errors refuse. Returned preparation errors clean only
/// new bar candidates; arbitrary effects are not rolled back.
///
/// # Panics
///
/// The existing qualified publication expects complete child orders and resolvable
/// retiring mounts. Callbacks must preserve these qualified bar relationships.
pub fn reconcile_bar_items_with<T, O>(
    tree: &mut WidgetTree,
    groups: &mut [(&mut MountedBarItems<T>, &[BarItemId])],
    mut can_remove: impl FnMut(&WidgetTree, BarItemId, &T) -> bool,
    mut factory: impl FnMut(BarItemId, &mut MountScope<'_>) -> Result<T, MountError>,
    mut prepare: impl FnMut(&mut WidgetTree, BarItemId, &T) -> Result<(), BarCustomizationError>,
    after_bar_prepared: impl FnOnce(&mut WidgetTree) -> Result<O, BarCustomizationError>,
) -> Result<(bool, O), BarCustomizationError> {
    check_mount_phase()?;
    unique_ids(groups.iter().flat_map(|(group, _)| group.ids()))?;
    unique_ids(groups.iter().flat_map(|(_, desired)| desired.iter().copied()))?;

    // Keep identities in their original group, then consult draft-retirement admission.
    let mut old = Vec::with_capacity(groups.len());
    for (group, desired) in groups.iter() {
        old.push(group.qualify(tree)?);
        for item in &group.items {
            if !desired.contains(&item.id) && groups.iter().any(|(_, other)| other.contains(&item.id)) {
                return Err(BarCustomizationError::InvalidTopology);
            }

            if !desired.contains(&item.id) && !can_remove(tree, item.id, &item.output) {
                return Err(BarCustomizationError::LiveDraft(item.id));
            }
        }
    }

    // An unchanged group set still participates in the synchronous companion preparation.
    if groups.iter().all(|(group, desired)| group.ids().eq(desired.iter().copied())) {
        // SPEC-HAL-422 INV-HAL422-PREPARED-PARTICIPANT also prepares the companion when bar orders are unchanged.
        return after_bar_prepared(tree).map(|output| (false, output));
    }

    let mut candidates: Vec<Vec<BarItem<T>>> = (0..groups.len()).map(|_| Vec::new()).collect();
    let preparation = (|| {
        for (index, (group, desired)) in groups.iter().enumerate() {
            for &id in *desired {
                if group.get(id).is_none() {
                    let (root, output) = mount(tree, old[index].0, item_recipe(id, &mut factory))?;
                    candidates[index].push(BarItem { id, root, output });
                }
            }
        }

        for items in &candidates {
            for item in items {
                prepare(tree, item.id, &item.output)?;
            }
        }

        // Check the whole direct-child relation before any irreversible removal.
        let mut orders = Vec::with_capacity(groups.len());
        for (index, (group, desired)) in groups.iter().enumerate() {
            let (parent, children) = &old[index];
            if tree.resolve_widget(&group.root)? != *parent {
                return Err(BarCustomizationError::InvalidTopology);
            }

            let mut nodes = BTreeMap::new();
            for item in group.items.iter().chain(&candidates[index]) {
                nodes.insert(item.id, tree.resolve_widget(&item.root)?);
            }
            let mut order = desired.iter().map(|id| nodes[id]).collect::<Vec<_>>();
            order.extend(group.items.iter().filter(|item| !desired.contains(&item.id)).map(|item| nodes[&item.id]));

            if order.len() != tree.children(*parent).len()
                || order.iter().any(|node| tree.parent(*node) != Some(*parent))
                || group.items.iter().zip(children).any(|(item, node)| nodes[&item.id] != *node)
            {
                return Err(BarCustomizationError::InvalidTopology);
            }
            orders.push(order);
        }

        // SPEC-HAL-422 INV-HAL422-PREPARED-PARTICIPANT runs the disjoint preparation after orders qualify, before publishing bars.
        Ok((orders, after_bar_prepared(tree)?))
    })();

    let (orders, companion) = match preparation {
        Ok(prepared) => prepared,
        Err(error) => {
            for item in candidates.into_iter().flatten() {
                if let Ok(node) = tree.resolve_widget(&item.root) {
                    tree.remove_node(node);
                }
            }
            return Err(error);
        }
    };

    // The companion must preserve these qualified bar relationships through publication.
    for (index, ((group, desired), new_items)) in groups.iter_mut().zip(candidates).enumerate() {
        tree.permute_direct_children(old[index].0, &orders[index])
            .expect("qualified complete bar child order");

        let mut items: BTreeMap<_, _> = std::mem::take(&mut group.items)
            .into_iter()
            .chain(new_items)
            .map(|item| (item.id, item))
            .collect();

        group.items = desired.iter().map(|id| items.remove(id).expect("prepared visible item")).collect();

        for (_, retired) in items {
            let node = tree.resolve_widget(&retired.root).expect("qualified retired bar item");
            tree.remove_node(node);
        }
    }

    Ok((true, companion))
}

/// Ordinary start/end content within a local horizontal Toolbar scroll owner.
/// An explicitly supplied customization trigger is a sibling outside that viewport.
/// The application retains values and preferences; this recipe supplies no polling or persistence.
pub struct StatusBar<S: Mount, E: Mount, C: Children = ()> {
    start:         S,
    end:           E,
    customization: C,
    spacing:       f32,
    padding:       EdgeInsets,
    params:        Option<FlexParams>,
}

/// Outputs of the completed status-bar assembly; the widget tree retains the real children.
/// Metadata does not add automatic unmounting or application value ownership.
pub struct MountedStatusBar<S, E, C> {
    /// The outer row Flex handle containing the Toolbar and any independent customization children.
    pub root: WidgetHandle<Flex>,

    /// The outer Toolbar handle, not its internal content strip or ScrollArea handle.
    pub strip: WidgetHandle<Toolbar>,

    /// The start recipe's exact output, within the Toolbar's growing start group.
    pub start: S,

    /// The end recipe's exact output, within the Toolbar's natural-size end group.
    pub end: E,

    /// The customization children construction's exact output, outside the Toolbar viewport.
    pub customization: C,
}

impl<S: Mount, E: Mount> StatusBar<S, E> {
    /// Stores start/end recipes with spacing `4.0`, padding `4.0` on every side and no customization.
    /// It mounts nothing and leaves parent-placement parameters unset.
    pub fn new(start: S, end: E) -> Self {
        Self {
            start,
            end,
            customization: (),
            spacing: 4.0,
            padding: EdgeInsets::all(4.0),
            params: None,
        }
    }

    /// Adds one customization trigger recipe as an independent sibling of the Toolbar viewport.
    /// Start/end recipes, spacing, padding and parent-placement parameters are preserved.
    pub fn with_customization(self, trigger: BarCustomizationRecipe) -> StatusBar<S, E, (BarCustomizationRecipe,)> {
        StatusBar {
            start:         self.start,
            end:           self.end,
            customization: (trigger,),
            spacing:       self.spacing,
            padding:       self.padding,
            params:        self.params,
        }
    }
}

impl<S: Mount, E: Mount, C: Children> StatusBar<S, E, C> {
    /// Stores raw spacing for the outer row and Toolbar group spacing; the last value wins.
    pub fn with_spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    /// Stores raw insets for the Toolbar content, without changing the outer row's placement.
    pub fn with_padding(mut self, padding: EdgeInsets) -> Self {
        self.padding = padding;
        self
    }

    /// Replaces parent-placement parameters on the outer status-bar Flex.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }
}

impl<S: Mount, E: Mount, C: Children> Mount for StatusBar<S, E, C> {
    /// The actual outer Flex/Toolbar handles and unchanged start, end and customization outputs.
    type Output = MountedStatusBar<S::Output, E::Output, C::Output>;
}

impl<S: Mount, E: Mount, C: Children> private::Sealed for StatusBar<S, E, C> {
    fn install(self, cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let mut recipe = flex(
            Flex::row().with_spacing(self.spacing).with_align_items(Alignment::Center),
            build(|scope| {
                let (strip, ((start,), (end,))) = scope.mount(
                    toolbar(
                        Toolbar::new()
                            .with_axis(Axis::Horizontal)
                            .with_padding(self.padding)
                            .with_group_spacing(self.spacing),
                        (
                            flex(Flex::row().with_align_items(Alignment::Center), (self.start,)).with_flex(FlexParams::new(1.0, 0.0, 0.0)),
                            flex(Flex::row().with_align_items(Alignment::Center), (self.end,)).with_flex(FlexParams::new(0.0, 0.0, 0.0)),
                        ),
                    )
                    .with_flex(FlexParams::flexible(1.0))
                    .capture(),
                )?;
                let customization = self.customization.install_children(private::Install::ordinary(scope.tree, scope.parent))?;
                Ok((strip, start, end, customization))
            }),
        );

        if let Some(params) = self.params {
            recipe = recipe.with_flex(params);
        }

        let installed = recipe.capture().install(cx)?;
        let (root, (strip, start, end, customization)) = installed.output;

        Ok(private::Installed {
            node:   installed.node,
            output: MountedStatusBar {
                root,
                strip,
                start,
                end,
                customization,
            },
        })
    }
}

enum RequestControl {
    Checkbox(WidgetHandle<Checkbox>),
    Restore(WidgetHandle<Button>),
}

/// A once-taken activation retaining its original trigger, occurrence, control and offered catalog.
/// It carries no preference writer. Reading or receiving it is not current request admission.
pub struct BarCustomizationRequest {
    bar:        WidgetHandle<Button>,
    occurrence: PopoverHandle,
    control:    RequestControl,
    intent:     BarCustomizationIntent,
    offered:    Rc<BarCatalog>,
}

impl BarCustomizationRequest {
    /// Copies the requested edit without qualifying the original control or accepting preferences.
    pub fn intent(&self) -> BarCustomizationIntent {
        self.intent
    }
}

type Requests = VecDeque<BarCustomizationRequest>;

/// One ordinary customization popup, its controls, offered catalog snapshot and request receiver.
/// Callbacks hold weak receivers. Dropping this output does not unmount the popup or
/// publish preferences, but later activations cannot retain the discarded receiver.
pub struct BarCustomizationOccurrence {
    handle:   PopoverHandle,
    requests: Rc<RefCell<Requests>>,
    checks:   Vec<(BarItemId, WidgetHandle<Checkbox>)>,
    restore:  WidgetHandle<Button>,
    offered:  Rc<BarCatalog>,
}

impl BarCustomizationOccurrence {
    /// Borrows this exact popup capability; status belongs to the existing popup lifecycle.
    pub fn handle(&self) -> &PopoverHandle {
        &self.handle
    }

    /// Borrows the original optional-item Checkbox handle, or returns `None`.
    /// Required items have labels instead; this lookup does not resolve or admit controls.
    pub fn checkbox(&self, id: BarItemId) -> Option<&WidgetHandle<Checkbox>> {
        self.checks.iter().find(|(item, _)| *item == id).map(|(_, handle)| handle)
    }

    /// Borrows the original Restore Defaults Button handle without admitting it.
    pub fn restore_button(&self) -> &WidgetHandle<Button> {
        &self.restore
    }

    /// Removes the oldest queued request once, or returns `None`; no admission or preference write occurs.
    pub fn take_request(&mut self) -> Option<BarCustomizationRequest> {
        self.requests.borrow_mut().pop_front()
    }

    /// Reports whether the receiver currently contains a request, without taking or admitting it.
    pub fn has_request(&self) -> bool {
        !self.requests.borrow().is_empty()
    }

    /// Projects accepted preferences onto this occurrence's ordinary optional-item checkboxes,
    /// including after refusal. It skips a `Closed` occurrence; otherwise each original handle
    /// is checked independently and individual access failures are ignored. Only changed
    /// checked states report local paint. There is no complete-success result, callback,
    /// intent emission or preference write.
    pub fn sync_accepted(&self, tree: &mut WidgetTree, preferences: &BarPreferences) {
        if matches!(self.handle.status(), PopoverStatus::Closed(_)) {
            return;
        }

        for (id, handle) in &self.checks {
            let entry = self.offered.entries.iter().find(|entry| entry.id == *id).expect("captured optional item");
            let checked = BarCatalog::visible(entry, preferences);
            let _ = tree.update_widget(handle, |checkbox, effects| {
                if checkbox.is_checked() != checked {
                    checkbox.set_checked(checked);
                    effects.invalidate_paint();
                }
            });
        }
    }
}

/// An exact retained local trigger and deferred open-request counter.
/// It qualifies received requests but does not own accepted preferences, storage or domain commands.
pub struct BarCustomization {
    trigger:       WidgetHandle<Button>,
    open_requests: Rc<Cell<usize>>,
}

/// A consumed recipe for one ordinary local customization trigger.
/// The trigger remains independent of the editable collection; mounting does not open its popup.
pub struct BarCustomizationRecipe {
    caption: String,
    params:  FlexParams,
}

/// Stores a customization-trigger caption with fixed natural parent sizing.
/// No catalog, controls, popup or saved preference is created until its existing owner acts.
pub fn bar_customization(caption: impl Into<String>) -> BarCustomizationRecipe {
    BarCustomizationRecipe {
        caption: caption.into(),
        params:  FlexParams::new(0.0, 0.0, 0.0),
    }
}

impl BarCustomizationRecipe {
    /// Replaces the trigger's parent-placement parameters for installation.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = params;
        self
    }
}

impl Mount for BarCustomizationRecipe {
    /// The mounted trigger handle and its deferred open-request receiver.
    type Output = BarCustomization;
}

impl private::Sealed for BarCustomizationRecipe {
    fn install(self, cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let open_requests = Rc::new(Cell::new(0_usize));
        let sender = Rc::downgrade(&open_requests);
        let installed = widget(Button::with_text(self.caption).on_click(move || {
            if let Some(requests) = sender.upgrade() {
                requests.set(requests.get().checked_add(1).expect("bar open request count exhausted"));
            }
        }))
        .with_flex(self.params)
        .capture()
        .install(cx)?;

        Ok(private::Installed {
            node:   installed.node,
            output: BarCustomization {
                trigger: installed.output,
                open_requests,
            },
        })
    }
}

impl BarCustomization {
    /// Borrows the actual trigger Button handle for checked access to that mount.
    pub fn trigger(&self) -> &WidgetHandle<Button> {
        &self.trigger
    }

    /// Consumes one pending trigger activation, returning `false` when the count is zero.
    /// Receipt neither opens nor admits a popup. Trigger callbacks panic on request-counter overflow.
    pub fn take_open_request(&self) -> bool {
        let count = self.open_requests.get();
        if count == 0 {
            return false;
        }

        self.open_requests.set(count - 1);
        true
    }

    /// Consumes an original request in the attached native primary base Screen's bar reducer.
    /// Requires the same trigger, a currently resolvable trigger mount, exact offered catalog
    /// value equality and current original popup/control admission. It then delegates to
    /// [`BarCatalog::propose`] without writing preferences or changing live groups.
    /// The caller owns draft refusal and simultaneous preference/mount publication.
    ///
    /// # Errors
    ///
    /// Returns `StaleRequest` when origin/snapshot/admission fails, otherwise the pure
    /// catalog proposal's errors. An accepted proposal alone is not completed publication.
    pub fn propose(
        &self,
        tree: &WidgetTree,
        app: &AppContext,
        catalog: &BarCatalog,
        preferences: &BarPreferences,
        request: BarCustomizationRequest,
    ) -> Result<Option<BarPreferences>, BarCustomizationError> {
        if request.bar != self.trigger || tree.resolve_widget(&self.trigger).is_err() || request.offered.as_ref() != catalog {
            return Err(BarCustomizationError::StaleRequest);
        }

        let admitted = match &request.control {
            RequestControl::Checkbox(handle) => request.occurrence.admits_bar_control(tree, app, handle),
            RequestControl::Restore(handle) => request.occurrence.admits_bar_control(tree, app, handle),
        };

        if !admitted {
            return Err(BarCustomizationError::StaleRequest);
        }

        catalog.propose(preferences, request.intent)
    }

    /// Opens the offered catalog with the existing native primary base Screen update owner.
    /// Required items become passive labels, optional items named ordinary checkboxes seeded
    /// from accepted preferences, and Restore Defaults an ordinary Button. The framed
    /// bounded ScrollArea and independent trigger retain their existing owners. Requests
    /// do not publish preferences or automatically close this occurrence.
    ///
    /// # Errors
    ///
    /// Rejects nonfinite or nonpositive `width`/`max_height` before construction and propagates
    /// ordinary anchored opening refusals.
    pub fn open(
        &self,
        tree: &mut WidgetTree,
        catalog: &BarCatalog,
        preferences: &BarPreferences,
        width: f32,
        max_height: f32,
    ) -> Result<BarCustomizationOccurrence, BarCustomizationError> {
        if !width.is_finite() || width <= 0.0 || !max_height.is_finite() || max_height <= 0.0 {
            return Err(BarCustomizationError::InvalidBounds);
        }

        const ROW_HEIGHT: f32 = 32.0;
        const ROW_SPACING: f32 = 4.0;
        let height = ((ROW_HEIGHT + ROW_SPACING) * (catalog.entries.len() + 1) as f32 - ROW_SPACING).min(max_height);
        let padding = Padding::all(6.0);

        let requests = Rc::new(RefCell::new(VecDeque::new()));
        let occurrence = Rc::new(OnceCell::<PopoverHandle>::new());
        let offered = Rc::new(catalog.clone());

        let rows = flex(
            Flex::column()
                .with_spacing(ROW_SPACING)
                .with_align_items(Alignment::Start)
                .with_scrollbar_content_clearance(),
            build(|scope| {
                let mut checks = Vec::new();
                for entry in catalog.entries() {
                    if entry.admission == BarItemAdmission::Required {
                        scope.mount(widget(Label::new(format!("{} (required)", entry.name))))?;
                        continue;
                    }

                    let item = entry.id;
                    let origin = Rc::new(OnceCell::<WidgetHandle<Checkbox>>::new());
                    let control = origin.clone();
                    let sender = Rc::downgrade(&requests);
                    let occurrence = occurrence.clone();
                    let offered = offered.clone();
                    let bar = self.trigger.clone();
                    let handle = scope.mount(
                        widget(
                            Checkbox::checked(BarCatalog::visible(entry, preferences))
                                .with_label(&entry.name)
                                .on_toggle_changed(move |visible| {
                                    if let (Some(sender), Some(handle), Some(occurrence)) = (sender.upgrade(), control.get(), occurrence.get())
                                        && occurrence.status() == PopoverStatus::Open
                                    {
                                        sender.borrow_mut().push_back(BarCustomizationRequest {
                                            bar:        bar.clone(),
                                            occurrence: occurrence.clone(),
                                            control:    RequestControl::Checkbox(handle.clone()),
                                            intent:     BarCustomizationIntent::SetVisible { item, visible },
                                            offered:    offered.clone(),
                                        });
                                    }
                                }),
                        )
                        .capture(),
                    )?;
                    assert!(origin.set(handle.clone()).is_ok());
                    checks.push((item, handle));
                }

                let origin = Rc::new(OnceCell::<WidgetHandle<Button>>::new());
                let control = origin.clone();
                let sender = Rc::downgrade(&requests);
                let occurrence = occurrence.clone();
                let offered = offered.clone();
                let bar = self.trigger.clone();
                let restore = scope.mount(
                    widget(Button::with_text("Restore Defaults").on_click(move || {
                        if let (Some(sender), Some(handle), Some(occurrence)) = (sender.upgrade(), control.get(), occurrence.get())
                            && occurrence.status() == PopoverStatus::Open
                        {
                            sender.borrow_mut().push_back(BarCustomizationRequest {
                                bar:        bar.clone(),
                                occurrence: occurrence.clone(),
                                control:    RequestControl::Restore(handle.clone()),
                                intent:     BarCustomizationIntent::RestoreDefaults,
                                offered:    offered.clone(),
                            });
                        }
                    }))
                    .capture(),
                )?;
                assert!(origin.set(restore.clone()).is_ok());
                Ok((checks, restore))
            }),
        );

        let body = flex(
            Flex::row().with_align_items(Alignment::Start),
            (panel(flex(Flex::column().with_align_items(Alignment::Stretch), (scroll_area(rows).with_flex(FlexParams::new(0.0, 1.0, height)),)))
                .with_padding(padding)
                .with_border(Color::TRANSPARENT, 1.0)
                .with_theme_border()
                .with_flex(FlexParams::new(0.0, 1.0, width)),),
        )
        .with_flex(FlexParams::new(0.0, 1.0, height + padding.vertical() + 2.0));

        let (handle, ((_, ((checks, restore),)),)) = open_popover(tree, &self.trigger, body)?;
        assert!(occurrence.set(handle.clone()).is_ok());

        Ok(BarCustomizationOccurrence {
            handle,
            requests,
            checks,
            restore,
            offered,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u64, admission: BarItemAdmission) -> BarCatalogEntry {
        BarCatalogEntry {
            id: BarItemId(id),
            name: format!("Item {id}"),
            admission,
        }
    }

    #[test]
    fn hal422_catalog_resolves_authored_order_and_preserves_local_saved_keys() {
        let required = BarItemAdmission::Required;
        let shown = BarItemAdmission::Optional { default_visible: true };
        let hidden = BarItemAdmission::Optional { default_visible: false };
        let previous = BarCatalog::new(vec![entry(2, shown), entry(1, required), entry(3, hidden)]).unwrap();
        let current = BarCatalog::new(vec![entry(1, required), entry(3, hidden), entry(4, shown), entry(2, shown)]).unwrap();
        // A saved required override has no admission effect; 99 is no longer
        // offered. Command enablement is deliberately absent from the catalog.
        let saved = BarPreferences::new(BTreeMap::from([(BarItemId(1), false), (BarItemId(2), false), (BarItemId(3), true), (BarItemId(99), true)]));
        let arrangements = [previous.resolve(&saved), previous.resolve(&BarPreferences::default())];
        assert_ne!(arrangements[0], arrangements[1]);
        for _prior in arrangements {
            assert_eq!(current.resolve(&saved), vec![BarItemId(1), BarItemId(3), BarItemId(4)]);
        }
        assert_eq!(saved.overrides().len(), 4);
        assert!(matches!(BarCatalog::new(vec![entry(1, required), entry(1, hidden)]), Err(BarCustomizationError::DuplicateItem(BarItemId(1)))));
        for item in [BarItemId(1), BarItemId(99)] {
            assert!(
                matches!(current.propose(&saved, BarCustomizationIntent::SetVisible { item, visible: false }), Err(BarCustomizationError::NotOptional(id)) if id == item)
            );
        }
        assert_eq!(
            current
                .propose(
                    &saved,
                    BarCustomizationIntent::SetVisible {
                        item: BarItemId(3),
                        visible: true
                    }
                )
                .unwrap(),
            None
        );
        let other_bar = saved.clone();
        let restored = current.propose(&saved, BarCustomizationIntent::RestoreDefaults).unwrap().unwrap();
        assert_eq!(restored.overrides(), &BTreeMap::from([(BarItemId(1), false), (BarItemId(99), true)]));
        assert_eq!(current.resolve(&restored), vec![BarItemId(1), BarItemId(4), BarItemId(2)]);
        assert_eq!(other_bar, saved);
        assert_eq!(current.propose(&restored, BarCustomizationIntent::RestoreDefaults).unwrap(), None);
    }

    #[test]
    fn hal422_preparation_failure_retires_only_candidates_across_groups() {
        let mut tree = WidgetTree::new();
        let parent = tree.create_root(Box::new(Flex::column()), None, 0);
        let make = |id, scope: &mut MountScope<'_>| scope.mount(widget(Label::new(format!("{id:?}"))).capture());
        let mut start = mount(&mut tree, parent, bar_items(Flex::row(), vec![BarItemId(1), BarItemId(2)], make).unwrap()).unwrap();
        let mut end = mount(&mut tree, parent, bar_items(Flex::row(), vec![BarItemId(4)], make).unwrap()).unwrap();
        let retained = start.get(BarItemId(1)).unwrap().clone();
        let retired = start.get(BarItemId(2)).unwrap().clone();
        let end_peer = end.get(BarItemId(4)).unwrap().clone();
        let start_target = [BarItemId(1), BarItemId(3)];
        let end_target = [BarItemId(5), BarItemId(4)];
        let mut prepared = Vec::new();
        let result = reconcile_bar_items(
            &mut tree,
            &mut [(&mut start, &start_target), (&mut end, &end_target)],
            |_, _, _| true,
            make,
            |_, id, handle| {
                prepared.push(handle.clone());
                if id == BarItemId(5) {
                    return Err(BarCustomizationError::Preparation("fixture refuses second candidate".into()));
                }
                Ok(())
            },
        );
        assert!(matches!(result, Err(BarCustomizationError::Preparation(_))));
        assert_eq!(prepared.len(), 2);
        assert!(prepared.iter().all(|handle| tree.resolve_widget(handle).is_err()));
        assert_eq!(start.ids().collect::<Vec<_>>(), vec![BarItemId(1), BarItemId(2)]);
        assert_eq!(end.ids().collect::<Vec<_>>(), vec![BarItemId(4)]);
        assert!(tree.resolve_widget(&retired).is_ok());
        assert!(reconcile_bar_items(&mut tree, &mut [(&mut start, &start_target), (&mut end, &end_target)], |_, _, _| true, make, |_, _, _| Ok(())).unwrap());
        assert_eq!(start.get(BarItemId(1)), Some(&retained));
        assert_eq!(end.get(BarItemId(4)), Some(&end_peer));
        assert!(tree.resolve_widget(&retired).is_err());
        assert_eq!(start.ids().collect::<Vec<_>>(), start_target);
        assert_eq!(end.ids().collect::<Vec<_>>(), end_target);
        assert!(start.get(BarItemId(3)).is_some());
        assert!(end.get(BarItemId(5)).is_some());
    }

    #[test]
    fn hal423_bar_preparation_refusal_preserves_mounted_items() {
        use crate::{core::theme::Theme, runtime::actions::{ActionExposure, ActionId, ActionKey, ActionTarget}};
        use super::super::{remove_mounted_flex, try_mount_flex_under};
        let mut tree = WidgetTree::new();
        let parent = tree.create_root(Box::new(Flex::column()), None, 0);
        let (disjoint, ()) = mount(&mut tree, parent, flex(Flex::column(), ()).capture()).unwrap();
        let (retired_parent, ()) = mount(&mut tree, parent, flex(Flex::column(), ()).capture()).unwrap();
        remove_mounted_flex(&mut tree, &retired_parent).unwrap();
        let make = |id, scope: &mut MountScope<'_>| scope.mount(widget(Button::with_text(format!("Item {id:?}"))).capture());
        let old = [BarItemId(1), BarItemId(2)];
        let desired = [BarItemId(1), BarItemId(3)];
        let mut group = mount(&mut tree, parent, bar_items(Flex::row(), old.to_vec(), make).unwrap()).unwrap();
        let peer = group.get(old[0]).unwrap().clone();
        let removed = group.get(old[1]).unwrap().clone();
        let action = ActionExposure::new(ActionKey::unit(ActionId(71423)).request(()), ActionTarget::contextual());
        let mut app = AppContext::new(Theme::light());
        let prepared = RefCell::new(Vec::new());
        let calls = Cell::new(0);
        let result = reconcile_bar_items_with(&mut tree, &mut [(&mut group, &desired)], |_, _, _| true, make,
            |tree, _, button| {
                app.bind_action_button_handle(tree, button, action.clone()).unwrap();
                prepared.borrow_mut().push(button.clone());
                Ok(())
            }, |tree| {
                calls.set(calls.get() + 1);
                assert!(tree.resolve_widget(&peer).is_ok() && tree.resolve_widget(&removed).is_ok());
                assert_eq!(prepared.borrow().len(), 1);
                assert!(tree.resolve_widget(&prepared.borrow()[0]).is_ok());
                try_mount_flex_under(tree, &retired_parent, Flex::column(), |_, root| Ok::<_, BarCustomizationError>(root))
            });
        assert!(matches!(result, Err(BarCustomizationError::Access(_))));
        assert_eq!(calls.get(), 1);
        assert_eq!(group.ids().collect::<Vec<_>>(), old);
        assert_eq!(group.get(old[0]), Some(&peer));
        assert_eq!(group.get(old[1]), Some(&removed));
        assert!(tree.resolve_widget(&prepared.borrow()[0]).is_err());
        for (target, allow_remove) in [([old[0], old[0]], true), (desired, false)] {
            let result = reconcile_bar_items_with(&mut tree, &mut [(&mut group, &target)], |_, _, _| allow_remove, make,
                |_, _, _| panic!("early refusal cannot prepare an item"), |_| { calls.set(calls.get() + 1); Ok(()) });
            assert!(result.is_err());
            assert_eq!(calls.get(), 1);
            assert_eq!(group.ids().collect::<Vec<_>>(), old);
        }
        assert_eq!(reconcile_bar_items_with(&mut tree, &mut [(&mut group, &old)], |_, _, _| true, make,
            |_, _, _| panic!("unchanged group"), |_| { calls.set(calls.get() + 1); Ok(42) }).unwrap(), (false, 42));
        let (changed, branch) = reconcile_bar_items_with(&mut tree, &mut [(&mut group, &desired)], |_, _, _| true, make,
            |tree, _, button| { app.bind_action_button_handle(tree, button, action.clone()).unwrap(); Ok(()) },
            |tree| { calls.set(calls.get() + 1); try_mount_flex_under(tree, &disjoint, Flex::column(), |_, root| Ok::<_, BarCustomizationError>(root)) }).unwrap();
        assert!(changed);
        assert_eq!(calls.get(), 3);
        assert_eq!(group.ids().collect::<Vec<_>>(), desired);
        assert_eq!(group.get(desired[0]), Some(&peer));
        assert!(tree.resolve_widget(&removed).is_err());
        assert!(tree.resolve_widget(&branch).is_ok());
    }
}
