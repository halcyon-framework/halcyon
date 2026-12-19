//! HAL-422 local retained bar composition. Values and saved preferences belong
//! to the application; the ordinary controls and Popover retain their owners.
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
    widgets::{button::Button, checkbox::Checkbox, flex::Flex, label::Label, toolbar::{Toolbar, ToolbarGroup}},
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{BTreeMap, HashSet, VecDeque},
    rc::Rc,
};

/// A presentation identity local to one explicitly owned bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BarItemId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarItemAdmission {
    Required,
    Optional { default_visible: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarCatalogEntry {
    pub id: BarItemId,
    pub name: String,
    pub admission: BarItemAdmission,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BarPreferences {
    overrides: BTreeMap<BarItemId, bool>,
}

impl BarPreferences {
    pub fn new(overrides: BTreeMap<BarItemId, bool>) -> Self {
        Self { overrides }
    }

    /// Includes saved identities that are not offered by the current catalog.
    pub fn overrides(&self) -> &BTreeMap<BarItemId, bool> {
        &self.overrides
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarCustomizationIntent {
    SetVisible { item: BarItemId, visible: bool },
    RestoreDefaults,
}

#[derive(Debug, thiserror::Error)]
pub enum BarCustomizationError {
    #[error("duplicate bar item {0:?}")]
    DuplicateItem(BarItemId),
    #[error("bar item {0:?} has no name")]
    EmptyName(BarItemId),
    #[error("bar item {0:?} is not offered for customization")]
    NotOptional(BarItemId),
    #[error("the original bar customization request is no longer admitted")]
    StaleRequest,
    #[error("bar group no longer owns its exact direct children")]
    InvalidTopology,
    #[error("removing bar item {0:?} would discard a live draft")]
    LiveDraft(BarItemId),
    #[error("bar item preparation refused: {0}")]
    Preparation(String),
    #[error("customization width and height must be finite and positive")]
    InvalidBounds,
    #[error(transparent)]
    Mount(#[from] MountError),
    #[error(transparent)]
    Access(#[from] WidgetAccessError),
    #[error(transparent)]
    Open(#[from] PopoverOpenError),
}

/// Authored order and admission, independent of geometry and command enablement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarCatalog {
    entries: Vec<BarCatalogEntry>,
}

impl BarCatalog {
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

    pub fn entries(&self) -> &[BarCatalogEntry] {
        &self.entries
    }

    fn visible(entry: &BarCatalogEntry, preferences: &BarPreferences) -> bool {
        match entry.admission {
            BarItemAdmission::Required => true,
            BarItemAdmission::Optional { default_visible } => preferences.overrides.get(&entry.id).copied().unwrap_or(default_visible),
        }
    }

    pub fn resolve(&self, preferences: &BarPreferences) -> Vec<BarItemId> {
        self.entries
            .iter()
            .filter(|entry| Self::visible(entry, preferences))
            .map(|entry| entry.id)
            .collect()
    }

    /// Prepare a saved preference edit without publishing it or consulting mounts.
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

/// One real ordered group. The application supplies the item recipes and
/// receives their typed outputs. Every item has its own ordinary ToolbarGroup root.
pub struct MountedBarItems<T> {
    root: WidgetHandle<Flex>,
    items: Vec<BarItem<T>>,
}

struct BarItem<T> {
    id: BarItemId,
    root: WidgetHandle<ToolbarGroup>,
    output: T,
}

impl<T> MountedBarItems<T> {
    pub fn root(&self) -> &WidgetHandle<Flex> {
        &self.root
    }

    pub fn ids(&self) -> impl Iterator<Item = BarItemId> + '_ {
        self.items.iter().map(|item| item.id)
    }

    pub fn get(&self, id: BarItemId) -> Option<&T> {
        self.items.iter().find(|item| item.id == id).map(|item| &item.output)
    }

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

pub struct BarItemsRecipe<F, T> {
    layout: Flex,
    visible: Vec<BarItemId>,
    factory: F,
    params: Option<FlexParams>,
    output: std::marker::PhantomData<fn() -> T>,
}

/// Mount actual item recipes in authored order. Use the catalog's resolved
/// identities for each group; inactive items have no child or input target.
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
            node: installed.node,
            output: MountedBarItems { root, items },
        })
    }
}

/// Synchronously project a proposed resolved set across the bar's local groups.
/// The application checks draft retirement and prepares all new exposures before
/// any old mount retires. On error the candidates alone are removed. Publish the
/// corresponding saved preference only after this operation succeeds.
pub fn reconcile_bar_items<T>(
    tree: &mut WidgetTree,
    groups: &mut [(&mut MountedBarItems<T>, &[BarItemId])],
    can_remove: impl FnMut(&WidgetTree, BarItemId, &T) -> bool,
    factory: impl FnMut(BarItemId, &mut MountScope<'_>) -> Result<T, MountError>,
    prepare: impl FnMut(&mut WidgetTree, BarItemId, &T) -> Result<(), BarCustomizationError>,
) -> Result<bool, BarCustomizationError> {
    reconcile_bar_items_with(tree, groups, can_remove, factory, prepare, |_| Ok(())).map(|(changed, ())| changed)
}

/// INV-HAL422-PREPARED-PARTICIPANT: prepare a disjoint ordinary branch after
/// all bar candidates and child orders qualify, before retiring any old item.
/// The companion cleans up its own candidates on error and owns no bar mutation.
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
    if groups.iter().all(|(group, desired)| group.ids().eq(desired.iter().copied())) {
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

/// Ordinary start/end groups within a local horizontal Toolbar scroll owner.
/// The optional customization trigger is a sibling of that viewport.
pub struct StatusBar<S: Mount, E: Mount, C: Children = ()> {
    start: S,
    end: E,
    customization: C,
    spacing: f32,
    padding: EdgeInsets,
    params: Option<FlexParams>,
}

pub struct MountedStatusBar<S, E, C> {
    pub root: WidgetHandle<Flex>,
    pub strip: WidgetHandle<Toolbar>,
    pub start: S,
    pub end: E,
    pub customization: C,
}

impl<S: Mount, E: Mount> StatusBar<S, E> {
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

    pub fn with_customization(self, trigger: BarCustomizationRecipe) -> StatusBar<S, E, (BarCustomizationRecipe,)> {
        StatusBar {
            start: self.start,
            end: self.end,
            customization: (trigger,),
            spacing: self.spacing,
            padding: self.padding,
            params: self.params,
        }
    }
}

impl<S: Mount, E: Mount, C: Children> StatusBar<S, E, C> {
    pub fn with_spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    pub fn with_padding(mut self, padding: EdgeInsets) -> Self {
        self.padding = padding;
        self
    }

    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }
}

impl<S: Mount, E: Mount, C: Children> Mount for StatusBar<S, E, C> {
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
            node: installed.node,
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

/// An original, once-taken activation. It carries no preference writer.
pub struct BarCustomizationRequest {
    bar: WidgetHandle<Button>,
    occurrence: PopoverHandle,
    control: RequestControl,
    intent: BarCustomizationIntent,
    offered: Rc<BarCatalog>,
}

impl BarCustomizationRequest {
    pub fn intent(&self) -> BarCustomizationIntent {
        self.intent
    }
}

type Requests = VecDeque<BarCustomizationRequest>;

pub struct BarCustomizationOccurrence {
    handle: PopoverHandle,
    requests: Rc<RefCell<Requests>>,
    checks: Vec<(BarItemId, WidgetHandle<Checkbox>)>,
    restore: WidgetHandle<Button>,
    offered: Rc<BarCatalog>,
}

impl BarCustomizationOccurrence {
    pub fn handle(&self) -> &PopoverHandle {
        &self.handle
    }

    pub fn checkbox(&self, id: BarItemId) -> Option<&WidgetHandle<Checkbox>> {
        self.checks.iter().find(|(item, _)| *item == id).map(|(_, handle)| handle)
    }

    pub fn restore_button(&self) -> &WidgetHandle<Button> {
        &self.restore
    }

    pub fn take_request(&mut self) -> Option<BarCustomizationRequest> {
        self.requests.borrow_mut().pop_front()
    }

    pub fn has_request(&self) -> bool {
        !self.requests.borrow().is_empty()
    }

    /// Apply the accepted preference projection to the ordinary checkboxes,
    /// including after a refused activation. Programmatic updates emit no intent.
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

/// Exact retained local trigger and ordinary deferred open requests.
pub struct BarCustomization {
    trigger: WidgetHandle<Button>,
    open_requests: Rc<Cell<usize>>,
}

pub struct BarCustomizationRecipe {
    caption: String,
    params: FlexParams,
}

pub fn bar_customization(caption: impl Into<String>) -> BarCustomizationRecipe {
    BarCustomizationRecipe {
        caption: caption.into(),
        params: FlexParams::new(0.0, 0.0, 0.0),
    }
}

impl BarCustomizationRecipe {
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = params;
        self
    }
}

impl Mount for BarCustomizationRecipe {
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
            node: installed.node,
            output: BarCustomization {
                trigger: installed.output,
                open_requests,
            },
        })
    }
}

impl BarCustomization {
    pub fn trigger(&self) -> &WidgetHandle<Button> {
        &self.trigger
    }

    pub fn take_open_request(&self) -> bool {
        let count = self.open_requests.get();
        if count == 0 {
            return false;
        }
        self.open_requests.set(count - 1);
        true
    }

    /// Qualify the original mount, bar and occurrence in the attached native
    /// primary base Screen's reducer, then prepare a pure edit.
    /// The caller still owns draft refusal and simultaneous preference/mount publication.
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

    /// Open with the existing native primary base Screen update owner.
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
                                            bar: bar.clone(),
                                            occurrence: occurrence.clone(),
                                            control: RequestControl::Checkbox(handle.clone()),
                                            intent: BarCustomizationIntent::SetVisible { item, visible },
                                            offered: offered.clone(),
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
                                bar: bar.clone(),
                                occurrence: occurrence.clone(),
                                control: RequestControl::Restore(handle.clone()),
                                intent: BarCustomizationIntent::RestoreDefaults,
                                offered: offered.clone(),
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
