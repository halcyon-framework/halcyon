//! Cell realization, painting and retained editor mechanics over shared HTS state.
//!
//! The existing HAL260A cell contract and PM016 realization boundary separate
//! provider data from retained body work. [`CellMechanicsSubstrate`] shares the
//! hierarchical substrate, caches explicit cell projections and tracks editor
//! mounts, sessions and outcomes. It uses existing layout, paint and widget-tree
//! owners; this module is not a widget-independent data-only engine.
//!
//! Consumers retain permission, domain validation/commit, input interpretation
//! and the framework's HAL328 focus/capture authority. Content-width measurement
//! uses the actual source-revision/scale cache; setting a source does not install
//! observers or create additional invalidation keys.

use std::{
    cell::{Ref, RefCell, RefMut},
    collections::{HashMap, HashSet, VecDeque},
    rc::Rc,
};

use crate::{
    core::{
        composite_text_edit::{CompositeEditOutcome, CompositeEditorId},
        icon::IconId,
        layout::Constraints,
        math::{RectF, Size},
        paint::LAYER_CONTENT,
        text_engine::{UiText, compute_control_text_baseline_y},
        theme::Theme,
        widget::{LayoutContext, PaintContext, Widget},
        widget_tree::{NodeId, WidgetKey, WidgetTree},
    },
    engines::{
        cell_source::{
            Cell, CellEditorFactory, CellSource, ComboBoxCellEditorSpec, EditExitReason, PermissionAction, PermissionQuery, PermissionResult, PropertyValue,
            RowArchetype, Severity,
        },
        hierarchical::{HierarchicalTabularSubstrate, SharedHts, VisibleRow},
    },
    model::tabular::column::ColumnId,
    platform::font_manager::DesktopFont,
    utils::id::TreeWidgetId,
    widgets::tabular_view::data_adapter::OrderRevision,
};

fn cell_font(theme: &Theme, value: &PropertyValue) -> UiText {
    let role = match value {
        PropertyValue::Integer(_) | PropertyValue::Float(_) => DesktopFont::Medium,
        PropertyValue::Badge(_, Severity::Error) => DesktopFont::Bold,
        _ => DesktopFont::Regular,
    };
    theme.ui_text(theme.typography.font_size, role)
}

/// One explicitly requested cell choice role, independent of recyclable node slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct CompositeChoiceRoleKey {
    pub row_id:    u64,
    pub column_id: ColumnId,
}

/// Pure layout output. The engine attaches the publishing body's concrete mount.
#[derive(Debug, Clone)]
pub(crate) struct CompositeChoiceRole {
    pub key:        CompositeChoiceRoleKey,
    pub widget_key: WidgetKey,
    pub rect:       RectF,
}

/// A structural request carries identity only; Layout retains rect authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CompositeChoiceIdentity {
    pub key:        CompositeChoiceRoleKey,
    pub widget_key: WidgetKey,
}

#[derive(Clone)]
pub(crate) struct CompositeChoiceWindowBasis {
    pub viewport: crate::core::math::Size,
    pub visual_y: f32,
    pub cutoff:   crate::core::widget_tree::GeometryCausalCutoff,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CompositeChoiceWindow {
    pub viewport: crate::core::math::Size,
    pub visual_y: f32,
}

#[derive(Debug, Clone)]
pub(crate) struct CompositeChoiceManifest {
    pub provider_revision: OrderRevision,
    pub roles:             Vec<CompositeChoiceRole>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CompositeChoiceReadiness {
    Pending,
    Denied,
    Error,
    Missing,
    PolicyDenied,
    Stale,
    Unavailable,
}

pub(crate) enum CompositeChoiceAdmission {
    Ready(ResidentCellSpec),
    NonReady(CompositeChoiceReadiness),
    Retired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResidentCellFamily {
    Choice,
    DateTime,
    Text,
}

#[derive(Clone)]
pub(crate) enum ResidentCellSpec {
    Choice(ComboBoxCellEditorSpec),
    DateTime(crate::engines::cell_source::DateTimeCellEditorSpec),
    Text(crate::engines::cell_source::PreparedTextCell),
}

impl ResidentCellSpec {
    pub(crate) fn family(&self) -> ResidentCellFamily {
        match self {
            Self::Choice(_) => ResidentCellFamily::Choice,
            Self::DateTime(_) => ResidentCellFamily::DateTime,
            Self::Text(_) => ResidentCellFamily::Text,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ResidentCellTarget {
    Choice(CompositeEditorId),
    DateTime(crate::core::widget_tree::WidgetMountToken),
    Text(crate::core::widget_tree::WidgetMountToken),
}

impl ResidentCellTarget {
    pub(crate) fn owner(&self) -> TreeWidgetId {
        match self {
            Self::Choice(id) => id.host,
            Self::DateTime(mount) | Self::Text(mount) => mount.owner(),
        }
    }

    fn family(&self) -> ResidentCellFamily {
        match self {
            Self::Choice(_) => ResidentCellFamily::Choice,
            Self::DateTime(_) => ResidentCellFamily::DateTime,
            Self::Text(_) => ResidentCellFamily::Text,
        }
    }

    pub(crate) fn valid(&self, tree: &WidgetTree) -> bool {
        match self {
            Self::Choice(id) => tree.validate_composite_editor(id).is_ok(),
            Self::DateTime(mount) | Self::Text(mount) => mount.is_live() && tree.concrete_mount(mount.owner()).as_ref() == Some(mount),
        }
    }

    pub(crate) fn ready(&self, tree: &WidgetTree) -> bool {
        match self {
            Self::Choice(id) => tree.composite_editor_ready(id),
            Self::DateTime(mount) => {
                self.valid(tree)
                    && tree
                        .find_by_id(mount.owner())
                        .and_then(|node| tree.node(node))
                        .is_some_and(|node| matches!(node.resident_cell_host, crate::core::widget_tree::ResidentCellHost::DateTime { ready: true }))
            }
            Self::Text(mount) => {
                self.valid(tree)
                    && tree.find_by_id(mount.owner()).and_then(|node| tree.node(node))
                        .is_some_and(|node| matches!(node.resident_cell_host, crate::core::widget_tree::ResidentCellHost::Text { ready: true }))
            }
        }
    }
}

pub(crate) enum ResidentCellCommit {
    Choice(String),
    DateTime(crate::model::date_time::DateTimeSelection),
    Text {
        mount: crate::core::widget_tree::WidgetMountToken,
        edit:  crate::engines::cell_source::TextCellEdit,
    },
}

/// Current Phase-2 facts for an exact mount in the data owner's bounded set.
pub(crate) struct CompositeChoiceMountFacts {
    pub target: ResidentCellTarget,
    pub pinned: bool,
}

/// Phase-2 work is consumed immediately after the data-owner borrow ends.
pub(crate) enum CompositeChoiceWork {
    Mount {
        role:         CompositeChoiceRoleKey,
        key:          WidgetKey,
        widget:       Box<dyn Widget>,
        family:       ResidentCellFamily,
        text_binding: Option<Rc<RefCell<Option<crate::core::widget_tree::WidgetMountToken>>>>,
    },
    Sync {
        role:    CompositeChoiceRoleKey,
        target:  ResidentCellTarget,
        spec:    ResidentCellSpec,
        factory: Rc<dyn CellEditorFactory>,
    },
    SyncBool {
        binding:  crate::core::appearance::CellEditorEmbedding,
        revision: u64,
        facts:    Option<(bool, bool)>,
        factory:  Rc<dyn CellEditorFactory>,
    },
    Remove {
        role:   CompositeChoiceRoleKey,
        node:   NodeId,
        owner:  TreeWidgetId,
        target: ResidentCellTarget,
    },
    NonReady {
        role:   CompositeChoiceRoleKey,
        target: Option<ResidentCellTarget>,
        reason: CompositeChoiceReadiness,
    },
}

pub(crate) enum CompositeChoiceSettlement {
    Mounted {
        role:   CompositeChoiceRoleKey,
        node:   NodeId,
        owner:  TreeWidgetId,
        target: ResidentCellTarget,
    },
    Synced {
        role:    CompositeChoiceRoleKey,
        outcome: CompositeEditOutcome,
    },
    Removed {
        role: CompositeChoiceRoleKey,
    },
    Rejected {
        role:    CompositeChoiceRoleKey,
        outcome: CompositeEditOutcome,
    },
    NonReady {
        role:   CompositeChoiceRoleKey,
        reason: CompositeChoiceReadiness,
    },
}

/// Private data-owner hook; it grants no tree, event, or peer-widget access.
pub(crate) trait CompositeChoiceOwner {
    #[cfg(test)]
    fn test_realized_choice_cells(&self) -> Vec<(CompositeChoiceRoleKey, RectF, String)> {
        Vec::new()
    }

    fn composite_choice_window_basis(&self) -> Option<CompositeChoiceWindowBasis> {
        None
    }

    fn collect_current_window_composite_choices(
        &mut self,
        _window: Option<CompositeChoiceWindow>,
        manifest: Option<CompositeChoiceManifest>,
        mounts: &HashMap<CompositeChoiceRoleKey, CompositeChoiceMountFacts>,
    ) -> Vec<CompositeChoiceWork> {
        self.collect_composite_choice_work(manifest, mounts)
    }

    /// Closed ListView ancestor notification; other cell consumers have no row hover.
    fn clear_list_view_row_hover(&mut self) -> bool {
        false
    }

    /// Only ListView's existing body owner supplies this closed edge handoff.
    fn list_view_cell_edges(&self, _rect: RectF) -> Option<crate::core::appearance::ListViewCellEdgeInput> {
        None
    }

    fn mounted_composite_choice_targets(&self) -> Vec<(CompositeChoiceRoleKey, ResidentCellTarget)>;

    fn bool_editor_binding_current(&self, _binding: &crate::core::appearance::CellEditorEmbedding, _revision: u64) -> bool {
        false
    }

    fn collect_composite_choice_work(
        &mut self,
        manifest: Option<CompositeChoiceManifest>,
        mounts: &HashMap<CompositeChoiceRoleKey, CompositeChoiceMountFacts>,
    ) -> Vec<CompositeChoiceWork>;

    fn settle_composite_choice_work(&mut self, settlement: CompositeChoiceSettlement);
}

struct MountedCompositeChoice {
    node:   NodeId,
    owner:  TreeWidgetId,
    target: ResidentCellTarget,
    ready:  bool,
}

struct MountedBoolEditor {
    node:    NodeId,
    binding: Option<crate::core::appearance::CellEditorEmbedding>,
}

impl MountedCompositeChoice {
    fn remove(&self, role: CompositeChoiceRoleKey) -> CompositeChoiceWork {
        CompositeChoiceWork::Remove {
            role,
            node: self.node,
            owner: self.owner,
            target: self.target.clone(),
        }
    }
}

// Three local units of symmetric slop around interior separator centers.
const SEPARATOR_HIT_HALF_WIDTH: f32 = 3.0;

/// Raw cell-mode cursor value used by the HAL260A consumer focus funnel.
///
/// The owning consumer keeps the row and column navigable and coordinates
/// selection, activation and transitions. Constructing or storing this value does
/// not validate an archetype, grant framework focus or acquire keyboard capture.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PeFocus {
    /// No current cell-mode cursor.
    None,
    /// Cell cursor at a consumer-qualified data row and column.
    Cell {
        /// Stable row identity supplied by the consumer.
        row_id: u64,
        /// Column identity whose navigability is maintained by the consumer.
        col_id: ColumnId,
    },
    /// Whole-row cursor for a consumer's band row.
    Band {
        /// Stable identity of the band row.
        row_id: u64,
    },
}

impl PeFocus {
    /// Column position when focused on a cell. `None` for `Band` and
    /// `PeFocus::None`.
    pub(crate) fn col_id(&self) -> Option<ColumnId> {
        match self {
            PeFocus::Cell { col_id, .. } => Some(*col_id),
            PeFocus::Band { .. } | PeFocus::None => None,
        }
    }

    /// Row identity when focused. `None` only on `PeFocus::None`.
    #[allow(dead_code, reason = "Retained row-axis identity projection for cell and band focus")]
    pub(crate) fn row_id(&self) -> Option<u64> {
        match self {
            PeFocus::Cell { row_id, .. } | PeFocus::Band { row_id } => Some(*row_id),
            PeFocus::None => None,
        }
    }
}

/// Requested on-demand editing state and optional post-mount identities.
///
/// [`CellMechanicsSubstrate::try_enter_edit`] applies the shared eligibility and
/// single-session guards. Direct construction or the raw session setter does not
/// validate identity consistency. Reconciliation records widget/node identities
/// after mounting; the substrate separately tracks its current mounted editor.
pub struct EditSession {
    /// Stable row identity of the requested edit cell.
    pub row_id:          u64,
    /// Column identity of the requested edit cell.
    pub column_id:       ColumnId,
    /// Optional widget identity recorded after a successful editor mount.
    pub child_widget_id: Option<TreeWidgetId>,
    /// Optional tree-node identity recorded after mounting; this value alone is not a live-mount proof.
    pub editor_node_id:  Option<NodeId>,
}

/// Editor-exit record queued for the consuming component.
///
/// The sink captures cell identity, reason and optional payload and can outlive
/// the immediate CMS borrow. Draining a record does not validate or commit it;
/// the consumer revalidates the current domain and applies its own exit policy.
pub struct EditOutcome {
    /// Captured row identity.
    pub row:    u64,
    /// Captured column identity.
    pub col:    ColumnId,
    /// Reported editor-exit reason, including cancellation.
    pub reason: EditExitReason,
    /// Optional payload supplied by the editor; not an accepted domain commit.
    pub value:  Option<PropertyValue>,
}

/// Shared HTS state with explicit cell projections and retained-editor bookkeeping.
///
/// The HAL260A consumer owns lawful mutation, permissions and domain commits.
/// CMS keeps one supplied shared topology handle, source/factory handles, realized
/// cell values, Bool/resident editor state, a raw cursor and one on-demand session.
///
/// Layout preparation and reconciliation use existing HTS and widget-tree owners.
/// Painting shapes/draws through the supplied paint context. None of these methods
/// creates a new input, keyboard, validation or application-state authority.
pub struct CellMechanicsSubstrate {
    // The supplied topology handle is shared; source replacement only stores a handle.
    hts:         SharedHts,
    cell_source: Option<Rc<RefCell<dyn CellSource>>>,

    // Initial sentinels force measurement. Colors do not qualify the retained widths.
    content_width_cache_revision: u64,
    content_width_cache_scale:    f32,
    content_width_cache_font:     Option<UiText>,
    content_width_cache_geometry: Option<(f32, f32)>,

    // Explicit row/column projection; a missing entry and a stored None remain distinct internally.
    realized_cell_values: HashMap<(u64, ColumnId), Option<Cell>>,
    realized_bool_cells:  bool,

    // Bool membership follows cached visible Bool cells; enablement does not select pool membership.
    always_mounted_editors: HashMap<(u64, ColumnId), MountedBoolEditor>,

    // Resident identities, current manifest and phase-two readiness are separate records.
    always_mounted_combo_box_editors:  HashMap<CompositeChoiceRoleKey, MountedCompositeChoice>,
    composite_choice_desired:          HashMap<CompositeChoiceRoleKey, CompositeChoiceIdentity>,
    composite_choice_revision:         Option<OrderRevision>,
    composite_choice_waiting_manifest: HashSet<CompositeChoiceRoleKey>,
    composite_choice_readiness:        HashMap<CompositeChoiceRoleKey, CompositeChoiceReadiness>,

    // Requested edit state and tracked mount state span deferred reconciliation.
    edit_session:      Option<EditSession>,
    current_edit_node: Option<NodeId>,
    current_edit_cell: Option<(u64, ColumnId)>,

    // The consumer maintains cursor validity and last-column relationships.
    focus:            PeFocus,
    last_data_column: Option<ColumnId>,

    // Factory replacement is explicit. Captured queue handles can outlive a CMS borrow.
    editor_factory: Option<Rc<dyn CellEditorFactory>>,
    edit_outcomes:  Rc<RefCell<VecDeque<EditOutcome>>>,
}

impl CellMechanicsSubstrate {
    /// Creates cell mechanics over the supplied shared HTS identity.
    ///
    /// Sources, factories, caches, pools, outcome queue and session start empty;
    /// focus and last data column are absent. Measurement markers start at
    /// `u64::MAX` and `f32::NAN`. No topology is copied or widgets mounted.
    pub fn new(hts: SharedHts) -> Self {
        Self {
            hts,
            cell_source: None,
            content_width_cache_revision: u64::MAX,
            content_width_cache_scale: f32::NAN,
            content_width_cache_font: None,
            content_width_cache_geometry: None,
            realized_cell_values: HashMap::new(),
            realized_bool_cells: false,
            always_mounted_editors: HashMap::new(),
            always_mounted_combo_box_editors: HashMap::new(),
            composite_choice_desired: HashMap::new(),
            composite_choice_revision: None,
            composite_choice_waiting_manifest: HashSet::new(),
            composite_choice_readiness: HashMap::new(),
            edit_session: None,
            current_edit_node: None,
            current_edit_cell: None,
            focus: PeFocus::None,
            last_data_column: None,
            editor_factory: None,
            edit_outcomes: Rc::new(RefCell::new(VecDeque::new())),
        }
    }

    /// Borrows the existing shared HTS for reading.
    ///
    /// Release the guard before incompatible shared-HTS work. This is a `RefCell`
    /// borrow, not a runtime-enforced frame capability.
    ///
    /// # Panics
    ///
    /// Panics while the HTS is mutably borrowed.
    pub fn hts(&self) -> Ref<'_, HierarchicalTabularSubstrate> {
        self.hts.borrow()
    }

    /// Borrows the existing shared HTS mutably.
    ///
    /// The caller retains legal mutation, scheduling and borrow-lifetime obligations.
    ///
    /// # Panics
    ///
    /// Panics while any incompatible HTS borrow is held.
    pub fn hts_mut(&self) -> RefMut<'_, HierarchicalTabularSubstrate> {
        self.hts.borrow_mut()
    }

    /// Clones the shared HTS handle, preserving substrate identity.
    ///
    /// This does not clone topology, refresh geometry or install an observer.
    pub fn hts_handle(&self) -> SharedHts {
        Rc::clone(&self.hts)
    }

    /// Replaces only the optional cell-source handle.
    ///
    /// `None` removes the handle. Realized values, measurement markers, editor pools
    /// and session state remain stored; the caller explicitly coordinates subsequent
    /// preparation, realization and lifecycle work.
    pub fn set_cell_source(&mut self, source: Option<Rc<RefCell<dyn CellSource>>>) {
        self.cell_source = source;
    }

    /// Replaces the editor factory with a new shared handle.
    ///
    /// Existing editors are not automatically retired or remounted by this setter.
    pub fn set_editor_factory(&mut self, factory: Box<dyn CellEditorFactory>) {
        self.editor_factory = Some(Rc::from(factory));
    }

    /// Drains the entire queued outcome sequence into a vector.
    ///
    /// The consumer owns current identity revalidation, exit policy and domain
    /// validation/commit. This method supplies neither a bounded queue nor an
    /// acceptance decision.
    pub fn drain_edit_outcomes(&mut self) -> Vec<EditOutcome> {
        self.edit_outcomes.borrow_mut().drain(..).collect()
    }

    /// Prepares content-width measurement and resolves HTS column geometry for layout.
    ///
    /// Measurement visits all topology nodes in configured visible elastic columns
    /// when the source revision, scale or UI font request changes. When a pass
    /// finds no visible elastic columns, it resets the measurement markers. If
    /// elastic columns exist without a source, it clears their content floors
    /// without updating the markers.
    ///
    /// After measurement, HTS retains its existing resolution preconditions, including
    /// rejection of pinned elastic columns and multiple visible scrollable elastics.
    /// Call at the owning layout boundary before consumers require resolved geometry.
    ///
    /// # Panics
    ///
    /// Retains shared-HTS/provider borrow failures and the HTS geometry owner's
    /// configuration and evaluation-cycle panic conditions.
    pub fn prepare_layout(&mut self, cx: &mut LayoutContext<'_>, available_width: f32, scale_factor: f32) {
        let needs_measurement = {
            let current_rev = self.cell_source.as_ref().map(|cs| cs.borrow().revision()).unwrap_or(0);
            current_rev != self.content_width_cache_revision
                || scale_factor != self.content_width_cache_scale
                || self.content_width_cache_font != Some(cx.theme.ui_body(cx.theme.typography.font_size))
                || self.content_width_cache_geometry != Some((self.hts.borrow().row_height(), cx.theme.data_view_text_padding()))
        };
        if needs_measurement {
            self.measure_elastic_content_widths(cx, scale_factor);
        }

        self.hts.borrow_mut().resolve_geometry(available_width, scale_factor);
    }

    // Measure all topology nodes across configured visible elastic columns.
    // HTS retains its elastic-configuration checks.
    fn measure_elastic_content_widths(&mut self, cx: &mut LayoutContext<'_>, scale_factor: f32) {
        let body_font = cx.theme.ui_body(cx.theme.typography.font_size);
        let data_text_padding = cx.theme.data_view_text_padding();

        let elastic_columns: Vec<ColumnId> = self
            .hts
            .borrow()
            .column_model()
            .columns()
            .iter()
            .filter(|c| c.flex.is_some() && c.visible)
            .map(|c| c.id)
            .collect();

        let current_revision = self.cell_source.as_ref().map(|cs| cs.borrow().revision()).unwrap_or(0);

        if elastic_columns.is_empty() {
            // No elastic columns — clear cache markers so a future
            // elastic-column registration triggers measurement on the
            // first frame after registration.
            self.content_width_cache_revision = u64::MAX;
            self.content_width_cache_scale = f32::NAN;
            self.content_width_cache_font = None;
            self.content_width_cache_geometry = None;
            return;
        }

        let Some(source_rc) = self.cell_source.clone() else {
            // No cell source — nothing to measure. Clear elastic content
            // widths (revert to flex_share behavior).
            for col_id in &elastic_columns {
                self.hts.borrow_mut().set_column_content_width(*col_id, None);
            }
            return;
        };

        let row_height = self.hts.borrow().row_height();
        // Current Color-value swatch and gap match this module's painter.
        let swatch_overhead = (row_height - 6.0).max(0.0) + 4.0;

        let mut max_per_column: std::collections::HashMap<ColumnId, f32> = elastic_columns.iter().map(|id| (*id, 0.0_f32)).collect();

        // Borrow the source once and scan every physical topology node for measured columns.
        {
            let source = source_rc.borrow();
            let hts = self.hts.borrow();
            let topology = hts.topology();
            let node_count = topology.node_count();
            for i in 0..node_count {
                let node_id = topology.node_id(i);
                for col_id in &elastic_columns {
                    let cell_opt = source.cell(node_id, *col_id);
                    if let Some(cell) = cell_opt {
                        let display = cell.value.display_text();
                        if display.is_empty() {
                            continue;
                        }

                        let run = cell_font(cx.theme, &cell.value).shape(cx.text_engine, &display);
                        let text_overhead = 2.0 * data_text_padding;
                        let cell_swatch = if matches!(cell.value, PropertyValue::Color(_)) { swatch_overhead } else { 0.0 };
                        let total = run.width + text_overhead + cell_swatch;

                        if let Some(slot) = max_per_column.get_mut(col_id) {
                            if total > *slot {
                                *slot = total;
                            }
                        }
                    }
                }
            }
        }

        // Write measurements + update cache markers.
        for (col_id, max_width) in &max_per_column {
            let value = if *max_width > 0.0 { Some(*max_width) } else { None };
            self.hts.borrow_mut().set_column_content_width(*col_id, value);
        }

        self.content_width_cache_revision = current_revision;
        self.content_width_cache_scale = scale_factor;
        self.content_width_cache_font = Some(body_font);
        self.content_width_cache_geometry = Some((row_height, data_text_padding));
    }

    /// Replaces the realized cache from the supplied rows and current body-slot IDs.
    ///
    /// Clears the old map first. Without a source, returns with an empty map. Otherwise
    /// queries each row/slot pair and stores its `Option<Cell>` under stable identities;
    /// duplicate pairs overwrite earlier entries. This explicit projection does not
    /// certify a provider revision or live editor readiness.
    ///
    /// # Panics
    ///
    /// With a source present, panics if HTS column geometry is unavailable or an
    /// incompatible HTS/provider borrow is held.
    pub fn realize_cell_values(&mut self, visible_rows: &[VisibleRow]) {
        self.realized_cell_values.clear();
        self.realized_bool_cells = false;

        let Some(source_rc) = self.cell_source.clone() else {
            return;
        };

        let column_ids: Vec<ColumnId> = self.hts.borrow().column_layout().body_slots().map(|s| s.column_id).collect();

        let source = source_rc.borrow();
        for vr in visible_rows {
            for col_id in &column_ids {
                let cell_opt = source.cell(vr.node_id, *col_id);
                self.realized_bool_cells |= cell_opt.as_ref().is_some_and(|cell| matches!(cell.value, PropertyValue::Bool(_)));
                self.realized_cell_values.insert((vr.node_id, *col_id), cell_opt);
            }
        }
    }

    /// Replaces the realized cache using the supplied resolver for every row/body-slot pair.
    ///
    /// Clears old values, obtains current body-slot IDs and calls `resolve` per pair.
    /// It requires no registered cell source; duplicate identities use the last write.
    ///
    /// # Panics
    ///
    /// Panics if HTS column geometry is unavailable or incompatibly borrowed. Resolver
    /// failures retain the resolver's own behavior.
    pub fn realize_cell_values_with<F>(&mut self, visible_rows: &[VisibleRow], mut resolve: F)
    where
        F: FnMut(u64, ColumnId) -> Option<Cell>,
    {
        self.realized_cell_values.clear();
        self.realized_bool_cells = false;

        let column_ids: Vec<ColumnId> = self.hts.borrow().column_layout().body_slots().map(|s| s.column_id).collect();

        for vr in visible_rows {
            for col_id in &column_ids {
                let cell_opt = resolve(vr.node_id, *col_id);
                self.realized_bool_cells |= cell_opt.as_ref().is_some_and(|cell| matches!(cell.value, PropertyValue::Bool(_)));
                self.realized_cell_values.insert((vr.node_id, *col_id), cell_opt);
            }
        }
    }

    /// Borrows a cached cell by row and column identity.
    ///
    /// Returns `None` for both an absent key and a stored `None`. It neither queries
    /// the source nor validates that the supplied identities are currently visible.
    pub fn realized_cell_value(&self, node_id: u64, column_id: ColumnId) -> Option<&Cell> {
        self.realized_cell_values.get(&(node_id, column_id)).and_then(|opt| opt.as_ref())
    }

    pub(crate) fn has_realized_bool_cells(&self) -> bool {
        self.realized_bool_cells
    }

    /// Paints the supplied cell inside the full local `cell_rect` clip.
    ///
    /// Uses current data-view padding, theme colors and baseline metrics. Noneditable
    /// or outer `ReadOnly` values use secondary text; selected editable values use
    /// selected text. Color adds a swatch, Bool uses an outline/check-icon fallback,
    /// Badge draws severity text, and other values use their display text.
    ///
    /// This call formats/shapes text and mutates the scene/text-engine context while
    /// borrowing CMS immutably. The consumer suppresses inline painting when its real
    /// editor child owns the cell; this method does not query the source or route input.
    pub fn paint_one_cell(&self, cx: &mut PaintContext<'_>, cell: &Cell, cell_rect: RectF, is_selected: bool) {
        let theme = cx.theme;
        let font = cell_font(theme, &cell.value);
        let data_text_padding = theme.data_view_text_padding();
        let row_height = cell_rect.height;
        let cell_x = cell_rect.x;
        let row_y = cell_rect.y;

        let is_readonly = !cell.editable || matches!(cell.value, PropertyValue::ReadOnly(_));
        let value_color = if is_readonly {
            theme.colors.typography.secondary
        } else if is_selected {
            theme.colors.list.text_selected
        } else {
            theme.colors.list.text
        };

        cx.scene.begin_clip(cell_rect, None);

        let cell_inner_x = cell_x + data_text_padding;
        let mut content_x = cell_inner_x;
        let mut render_text = true;

        match &cell.value {
            PropertyValue::Color(c) => {
                let swatch_size = (row_height - 6.0).max(0.0);
                let swatch_y = row_y + (row_height - swatch_size) / 2.0;
                cx.scene
                    .push_rect(RectF::new(cell_inner_x, swatch_y, swatch_size, swatch_size), *c, LAYER_CONTENT, None);
                cx.scene.push_border_rect(
                    RectF::new(cell_inner_x, swatch_y, swatch_size, swatch_size),
                    theme.colors.borders.subtle,
                    1.0,
                    LAYER_CONTENT + 1,
                    None,
                );
                content_x = cell_inner_x + swatch_size + 4.0;
            }
            PropertyValue::Bool(b) => {
                let box_size = (row_height - 8.0).max(0.0);
                let box_x = cell_inner_x;
                let box_y = row_y + (row_height - box_size) / 2.0;
                cx.scene
                    .push_border_rect(RectF::new(box_x, box_y, box_size, box_size), theme.colors.borders.default, 1.0, LAYER_CONTENT, None);
                if *b {
                    if let Some(def) = cx.icon_registry.get(IconId::CHECK) {
                        cx.scene.push_icon(def, box_x, box_y, box_size, value_color, LAYER_CONTENT + 1);
                    }
                }
                render_text = false;
            }
            PropertyValue::Badge(label, severity) => {
                let badge_color = match severity {
                    Severity::Neutral => value_color,
                    Severity::Success => theme.colors.semantic.success,
                    Severity::Warning => theme.colors.semantic.warning,
                    Severity::Error => theme.colors.semantic.error,
                    Severity::Info => theme.colors.semantic.info,
                };
                let run = font.shape(cx.text_engine, label);
                let baseline_y = row_y + compute_control_text_baseline_y(row_height, run.ascent, run.descent, theme.typography.baseline_offset);
                let text_y = baseline_y - run.ascent;
                cx.text_engine.draw(&run, cell_inner_x, text_y, badge_color, LAYER_CONTENT + 2, cx.scene);
                render_text = false;
            }
            PropertyValue::String(_)
            | PropertyValue::Integer(_)
            | PropertyValue::Float(_)
            | PropertyValue::Choice { .. }
            | PropertyValue::KeyBinding(_)
            | PropertyValue::ReadOnly(_) => {
                // Fall through to display_text rendering below.
            }
        }

        if render_text {
            let display = cell.value.display_text();
            if !display.is_empty() {
                let run = font.shape(cx.text_engine, &display);
                let mut value = &cell.value;
                while let PropertyValue::ReadOnly(inner) = value {
                    value = inner;
                }
                if matches!(value, PropertyValue::Integer(_) | PropertyValue::Float(_)) {
                    content_x = theme.data_view_value_x(cell_rect, data_text_padding, run.width, true);
                }
                let baseline_y = row_y + compute_control_text_baseline_y(row_height, run.ascent, run.descent, theme.typography.baseline_offset);
                let text_y = baseline_y - run.ascent;
                cx.text_engine.draw(&run, content_x, text_y, value_color, LAYER_CONTENT + 2, cx.scene);
            }
        }

        cx.scene.end_clip();
    }

    /// Maps viewport-local Y to an index in the caller's supplied visible window.
    ///
    /// Uses the HTS row height and existing `f32` scroll-offset conversion, floor
    /// division and `first_sorted` subtraction. Returns `None` for the implemented
    /// viewport/height/window checks. No extra finite-value or precision guard is
    /// added; callers supply a coherent window and coordinate basis.
    pub fn hit_test_row(&self, local_y: f32, viewport_height: f32, first_sorted: usize, visible_count: usize) -> Option<usize> {
        let row_height = self.hts.borrow().row_height();
        // Preserve the current f32 scroll conversion used by this hit path.
        let scroll_offset = self.hts.borrow().scroll_offset() as f32;

        if row_height <= 0.0 || local_y < 0.0 || local_y >= viewport_height {
            return None;
        }

        let content_y = local_y + scroll_offset;
        let sorted_index = (content_y / row_height).floor() as usize;

        if sorted_index < first_sorted {
            return None;
        }

        let vi = sorted_index - first_sorted;
        if vi < visible_count { Some(vi) } else { None }
    }

    /// Queries a row/column identity from local coordinates and a supplied row window.
    ///
    /// Delegates Y resolution to [`hit_test_row`](Self::hit_test_row), rejects a
    /// registered source's Band archetype, then scans current body slots at
    /// `local_x + scroll_x`. Missing geometry or no matching slot returns `None`.
    /// Without a source, no Band rejection runs. The result grants no edit permission,
    /// focus or event authority.
    pub fn hit_test_cell(
        &self,
        local_x: f32,
        local_y: f32,
        viewport_height: f32,
        first_sorted: usize,
        visible_rows: &[VisibleRow],
        scroll_x: f32,
    ) -> Option<(u64, ColumnId)> {
        let vi = self.hit_test_row(local_y, viewport_height, first_sorted, visible_rows.len())?;
        let node_id = visible_rows.get(vi)?.node_id;

        if let Some(source_rc) = self.cell_source.as_ref() {
            if source_rc.borrow().row_archetype(node_id) == RowArchetype::Band {
                return None;
            }
        }

        let slots: Vec<_> = self.hts.borrow().try_column_layout()?.body_slots().collect();

        let geometry_x = local_x + scroll_x;
        let col_id = slots.iter().find(|s| geometry_x >= s.x && geometry_x < s.x + s.width).map(|s| s.column_id)?;

        Some((node_id, col_id))
    }

    /// Tests local X against interior body-slot separator centers.
    ///
    /// Uses `local_x + scroll_x`, centers at `slot.x + slot.width - 1.0` and
    /// symmetric slop of three local units. The final trailing separator is excluded;
    /// unavailable geometry returns `false`. This query does not check resizability
    /// or emit resize input.
    pub fn is_on_separator(&self, local_x: f32, scroll_x: f32) -> bool {
        let slots: Vec<_> = match self.hts.borrow().try_column_layout() {
            Some(view) => view.body_slots().collect(),
            None => return false,
        };

        if slots.len() <= 1 {
            return false;
        }

        let geometry_x = local_x + scroll_x;

        slots[..slots.len() - 1]
            .iter()
            .any(|slot| (geometry_x - (slot.x + slot.width - 1.0)).abs() <= SEPARATOR_HIT_HALF_WIDTH)
    }

    /// Reconciles factory-backed Bool children for the supplied nonempty visible window.
    ///
    /// The default enabled gate requires `cell.editable` and a source Edit permission
    /// for the body-slot ordinal. Every cached Bool in the window participates:
    /// permission controls disabled state, not mount inclusion. The default factory
    /// uses Checkbox; a custom factory retains its own widget implementation.
    ///
    /// Empty windows or a missing factory leave the existing pool untouched. A
    /// nonempty pass removes stale Bool children, synchronizes or mounts current ones
    /// and lays them out. Qualification refusal is logged while the child remains
    /// standalone. The captured toggle callback delegates domain work to the consumer.
    ///
    /// # Panics
    ///
    /// An active pass retains HTS geometry/borrow preconditions and factory failures.
    pub fn reconcile_always_mounted_editors<F>(&mut self, cx: &mut LayoutContext<'_>, self_node_id: NodeId, visible_rows: &[VisibleRow], on_bool_toggle: F)
    where
        F: Fn(u64, ColumnId, bool) + Clone + 'static,
    {
        let source_rc = self.cell_source.clone();
        self.reconcile_always_mounted_editors_with(
            cx,
            self_node_id,
            visible_rows,
            move |node_id, _col_id, slot_idx, cell| {
                if !cell.editable {
                    return false;
                }

                let Some(source_rc) = source_rc.as_ref() else {
                    return false;
                };

                let perm = source_rc.borrow().permission_check(PermissionQuery {
                    row_id:       node_id,
                    column_index: Some(slot_idx),
                    action:       PermissionAction::Edit,
                });

                matches!(perm, PermissionResult::Permit)
            },
            on_bool_toggle,
        );
    }

    // The caller proves an empty current projection before retiring the Bool pool.
    pub(crate) fn retire_always_mounted_editors(&mut self, tree: &mut WidgetTree) {
        for (_, mounted) in self.always_mounted_editors.drain() {
            tree.remove_node(mounted.node);
        }
    }

    /// Reconciles cached Bool children using a caller-supplied enabled-state gate.
    ///
    /// Calls the gate with stable row/column identity, body-slot ordinal and cell.
    /// This overload does not add an editability or permission check around that gate.
    /// Empty-window and missing-factory passes preserve the pool; the default intrinsic
    /// allocation uses existing checkbox metrics and HTS row/scroll arithmetic.
    ///
    /// Callbacks only report toggles; the consuming owner validates and commits data.
    ///
    /// # Panics
    ///
    /// An active pass retains HTS geometry/borrow preconditions and factory failures.
    pub fn reconcile_always_mounted_editors_with<F, P>(
        &mut self,
        cx: &mut LayoutContext<'_>,
        self_node_id: NodeId,
        visible_rows: &[VisibleRow],
        mut is_bool_editor_enabled: P,
        on_bool_toggle: F,
    ) where
        F: Fn(u64, ColumnId, bool) + Clone + 'static,
        P: FnMut(u64, ColumnId, usize, &Cell) -> bool,
    {
        self.reconcile_bool_editors(
            cx,
            self_node_id,
            visible_rows,
            None,
            move |_, row, column, ordinal, cell| Some((is_bool_editor_enabled(row, column, ordinal, cell), None)),
            move |row, column, value, _| on_bool_toggle(row, column, value),
        );
    }

    pub(crate) fn reconcile_listview_bool_editors_with<F, P>(
        &mut self,
        cx: &mut LayoutContext<'_>,
        self_node_id: NodeId,
        visible_rows: &[VisibleRow],
        cell_rect: &dyn Fn(usize, f32, f32) -> RectF,
        mut is_bool_editor_enabled: P,
        on_bool_toggle: F,
    ) where
        F: Fn(u64, ColumnId, bool) + Clone + 'static,
        P: FnMut(u64, ColumnId, usize, &Cell) -> bool,
    {
        self.reconcile_bool_editors(
            cx,
            self_node_id,
            visible_rows,
            Some(cell_rect),
            move |_, row, column, ordinal, cell| Some((is_bool_editor_enabled(row, column, ordinal, cell), None)),
            move |row, column, value, _| on_bool_toggle(row, column, value),
        );
    }

    // The embedding owns eligibility and its real viewport allocation. The weak
    // lease expires with the factory callback, so deferred work cannot outlive it.
    pub(crate) fn reconcile_qualified_bool_editors<F, P>(
        &mut self,
        cx: &mut LayoutContext<'_>,
        self_node_id: NodeId,
        visible_rows: &[VisibleRow],
        classify: P,
        on_bool_toggle: F,
    ) where
        F: Fn(u64, ColumnId, bool, std::rc::Weak<()>) + Clone + 'static,
        P: FnMut(usize, u64, ColumnId, usize, &Cell) -> Option<(bool, Option<RectF>)>,
    {
        self.reconcile_bool_editors(cx, self_node_id, visible_rows, None, classify, on_bool_toggle);
    }

    fn reconcile_bool_editors<F, P>(
        &mut self,
        cx: &mut LayoutContext<'_>,
        self_node_id: NodeId,
        visible_rows: &[VisibleRow],
        listview_cell_rect: Option<&dyn Fn(usize, f32, f32) -> RectF>,
        mut classify: P,
        on_bool_toggle: F,
    ) where
        F: Fn(u64, ColumnId, bool, std::rc::Weak<()>) + Clone + 'static,
        P: FnMut(usize, u64, ColumnId, usize, &Cell) -> Option<(bool, Option<RectF>)>,
    {
        // An empty measure window is not retirement evidence.
        // Keep child identities and their existing capture lifetimes until a nonempty projection.
        if visible_rows.is_empty() {
            return;
        }

        let Some(editor_factory) = self.editor_factory.as_ref() else {
            return;
        };

        // Permission column_index uses the body-slot ordinal, not the physical model index.
        let body_slot_ids: Vec<ColumnId> = self.hts.borrow().column_layout().body_slots().map(|s| s.column_id).collect();

        // Collect every cached Bool in the supplied window.
        // The factory owns the widget type; the gate supplies disabled-state policy.
        let mut mounted: Vec<(usize, u64, ColumnId, usize, bool, bool, Option<RectF>)> = Vec::new();
        for (vi, vr) in visible_rows.iter().enumerate() {
            for (slot_idx, col_id) in body_slot_ids.iter().enumerate() {
                let cell = match self.realized_cell_values.get(&(vr.node_id, *col_id)).and_then(|opt| opt.as_ref()) {
                    Some(c) => c,
                    None => continue,
                };

                let current_bool = match cell.value {
                    PropertyValue::Bool(b) => b,
                    _ => continue,
                };

                let Some((enabled, allocation)) = classify(vi, vr.node_id, *col_id, slot_idx, cell) else {
                    continue;
                };
                mounted.push((vi, vr.node_id, *col_id, slot_idx, current_bool, enabled, allocation));
            }
        }

        let mounted_keys: HashSet<(u64, ColumnId)> = mounted.iter().map(|(_, n, c, _, _, _, _)| (*n, *c)).collect();

        let intrinsic_rows = (listview_cell_rect.is_none() && mounted.iter().any(|entry| entry.6.is_none())).then(|| {
            let hts = self.hts.borrow();
            let row_height = hts.row_height();
            // Preserve the established intrinsic path only for its consumers.
            let scroll_offset = hts.scroll_offset() as f32;
            let first_sorted = if row_height > 0.0 { (scroll_offset / row_height).floor() as usize } else { 0 };
            (row_height, first_sorted)
        });

        // Stale removal: cells in the pool that are no longer mounted bool cells.
        let stale: Vec<(u64, ColumnId)> = self.always_mounted_editors.keys().filter(|key| !mounted_keys.contains(key)).copied().collect();
        for key in stale {
            if let Some(mounted) = self.always_mounted_editors.remove(&key) {
                cx.tree.remove_node(mounted.node);
            }
        }

        // Mount / sync each bool cell.
        let checkbox_size = cx.theme.geometry.checkbox.size;
        let cell_text_padding = cx.theme.list_geom.padding_x;

        // Body-slot rect lookup (re-borrow column_layout in a fresh scope
        // since the earlier borrow released).
        let slot_geom: HashMap<ColumnId, (f32, f32)> = self.hts.borrow().column_layout().body_slots().map(|s| (s.column_id, (s.x, s.width))).collect();

        for (vi, node_id, col_id, slot_idx, current_bool, enabled, allocation) in mounted {
            let key_pair = (node_id, col_id);
            // SPEC-HAL-189 INV-189-RECREATION and INV-189-FORBIDDEN preserve the mounted editor for the same cell.
            let child_node = if let Some(mounted) = self.always_mounted_editors.get(&key_pair) {
                let existing = mounted.node;
                // The default factory mirrors checked/disabled state without firing the toggle callback.
                if let Some(n) = cx.tree.node_mut(existing) {
                    editor_factory.sync_bool_editor(n.widget.as_mut(), current_bool, !enabled);
                }
                existing
            } else {
                let toggle_handler = on_bool_toggle.clone();
                let captured_col_id = col_id;
                let lease = Rc::new(());
                let editor = editor_factory.create_bool_editor(
                    current_bool,
                    !enabled,
                    (node_id, captured_col_id),
                    Box::new(move |new_val| {
                        toggle_handler(node_id, captured_col_id, new_val, Rc::downgrade(&lease));
                    }),
                );
                // The key masks row identity to 48 bits and body-slot ordinal to 15 bits.
                // Tag bit one separates this encoding from disclosure keys; masked values can collide.
                let key_u64 = ((node_id & 0x0000_FFFF_FFFF_FFFF) << 16) | ((slot_idx as u64 & 0x7FFF) << 1) | 1;
                let key = Some(WidgetKey::U64(key_u64));
                let child = cx.tree.add_child(self_node_id, editor, key, 0);
                let qualification = cx.tree.qualify_cell_editor(self_node_id, child, node_id, col_id);
                if let Err(refusal) = qualification {
                    tracing::warn!(?refusal, node_id, ?col_id, "HAL391 cell editor remains standalone");
                }

                let binding = qualification.ok().and_then(|_| {
                    Some(crate::core::appearance::CellEditorEmbedding {
                        row:      node_id,
                        column:   col_id,
                        consumer: cx.tree.concrete_mount(cx.tree.widget_id_for_node(self_node_id)?)?,
                        editor:   cx.tree.concrete_mount(cx.tree.widget_id_for_node(child)?)?,
                    })
                });
                self.always_mounted_editors.insert(key_pair, MountedBoolEditor { node: child, binding });

                child
            };

            let surface_changed = cx.tree.node_mut(child_node).is_some_and(|node| {
                node.parent == Some(self_node_id)
                    && node.cell_editor_presentation == crate::core::appearance::CellEditorPresentation::CellIntegrated
                    && crate::widgets::cell_editor_factory::set_listview_bool_surface(node.widget.as_mut(), listview_cell_rect.is_some())
            });
            if surface_changed {
                cx.tree.mark_paint_dirty(child_node);
            }

            if let Some((slot_x, slot_width)) = slot_geom.get(&col_id) {
                if let Some(rect) = allocation {
                    cx.layout_child(child_node, Constraints::tight(rect.size()));
                    cx.set_child_rect(child_node, rect);
                    continue;
                }
                if let Some(cell_rect) = listview_cell_rect {
                    let rect = cell_rect(vi, *slot_x, *slot_width);
                    cx.layout_child(child_node, Constraints::tight(Size::new(rect.width, rect.height)));
                    cx.set_child_rect(child_node, rect);
                    continue;
                }

                let (row_height, first_sorted) = intrinsic_rows.expect("intrinsic Bool allocation");
                cx.layout_child(child_node, Constraints::tight(Size::new(checkbox_size, row_height)));
                let cb_x = slot_x + cell_text_padding;
                let cy_offset = (row_height - checkbox_size) / 2.0;
                let by = (first_sorted + vi) as f32 * row_height + cy_offset;
                cx.set_child_rect(child_node, RectF::new(cb_x, by, checkbox_size, checkbox_size));
            } else {
                cx.layout_child(child_node, Constraints::tight(Size::new(0.0, 0.0)));
                cx.set_child_rect(child_node, RectF::zero());
            }
        }
    }

    pub(crate) fn has_composite_choice_roles(&self) -> bool {
        !self.always_mounted_combo_box_editors.is_empty() || !self.composite_choice_desired.is_empty()
    }

    pub(crate) fn has_mounted_bool_editors(&self) -> bool {
        !self.always_mounted_editors.is_empty()
    }

    pub(crate) fn bool_editor_binding_current(&self, binding: &crate::core::appearance::CellEditorEmbedding) -> bool {
        self.always_mounted_editors
            .get(&(binding.row, binding.column))
            .is_some_and(|mounted| mounted.binding.as_ref() == Some(binding))
    }

    // HAL391 §29: existing membership only. The caller supplies current prepared
    // cells; a missing Bool asks the ordinary structural owner to reconcile.
    pub(crate) fn collect_bool_sync_work(
        &mut self,
        revision: u64,
        refresh: bool,
        mut current: impl FnMut(u64, ColumnId) -> Result<Option<Cell>, CompositeChoiceReadiness>,
    ) -> Vec<CompositeChoiceWork> {
        let Some(factory) = &self.editor_factory else { return Vec::new() };
        let mut work = Vec::with_capacity(self.always_mounted_editors.len());
        for (&(row, column), mounted) in &self.always_mounted_editors {
            let Some(binding) = &mounted.binding else { continue };
            let observation = if refresh {
                current(row, column)
            } else {
                Ok(self.realized_cell_values.get(&(row, column)).cloned().flatten())
            };
            let cell = match observation {
                Ok(cell) => {
                    self.realized_cell_values.insert((row, column), cell.clone());
                    cell
                }
                // An unqualified cut requests structural reconciliation without
                // publishing fabricated missing data into the prepared cache.
                Err(_) => None,
            };
            let facts = cell.as_ref().and_then(|cell| match cell.value {
                PropertyValue::Bool(checked) => Some((checked, !cell.editable)),
                _ => None,
            });
            work.push(CompositeChoiceWork::SyncBool {
                binding: binding.clone(),
                revision,
                facts,
                factory: factory.clone(),
            });
        }

        work
    }

    pub(crate) fn mounted_composite_choice_targets(&self) -> Vec<(CompositeChoiceRoleKey, ResidentCellTarget)> {
        self.always_mounted_combo_box_editors
            .iter()
            .map(|(role, mounted)| (*role, mounted.target.clone()))
            .collect()
    }

    pub(crate) fn composite_choice_identities(&self) -> impl Iterator<Item = &CompositeChoiceIdentity> {
        self.composite_choice_desired.values()
    }

    // Check publication identity completeness; this predicate does not compare rectangles.
    pub(crate) fn composite_choice_manifest_applied(&self, revision: OrderRevision, roles: &[CompositeChoiceRole]) -> bool {
        self.composite_choice_revision == Some(revision)
            && self.composite_choice_waiting_manifest.is_empty()
            && self.composite_choice_desired.len() == roles.len()
            && roles.iter().all(|role| {
                self.composite_choice_desired
                    .get(&role.key)
                    .is_some_and(|desired| desired.widget_key == role.widget_key)
            })
    }

    // Plan phase-two work under the data-owner borrow; factory creation happens here, tree effects settle afterward.
    pub(crate) fn collect_composite_choice_identities<F>(
        &mut self,
        manifest: Option<(OrderRevision, HashMap<CompositeChoiceRoleKey, CompositeChoiceIdentity>)>,
        provider_revision: OrderRevision,
        mounts: &HashMap<CompositeChoiceRoleKey, CompositeChoiceMountFacts>,
        mut read_current: F,
        on_commit: Rc<dyn Fn(CompositeChoiceRoleKey, ResidentCellCommit)>,
    ) -> Vec<CompositeChoiceWork>
    where
        F: FnMut(CompositeChoiceRoleKey, bool) -> CompositeChoiceAdmission,
    {
        let mut work = Vec::new();
        if let Some((revision, roles)) = manifest {
            if revision == provider_revision {
                self.composite_choice_revision = Some(provider_revision);
                self.composite_choice_desired = roles;
                self.composite_choice_waiting_manifest
                    .retain(|key| self.composite_choice_desired.contains_key(key) || self.always_mounted_combo_box_editors.contains_key(key));
                for key in self.composite_choice_desired.keys() {
                    self.composite_choice_waiting_manifest.remove(key);
                }
                self.composite_choice_readiness
                    .retain(|key, _| self.composite_choice_desired.contains_key(key) || self.always_mounted_combo_box_editors.contains_key(key));
            } else {
                // A rejected structural description does not disturb independent live roles.
                for role in roles.into_values() {
                    if !self.always_mounted_combo_box_editors.contains_key(&role.key) {
                        work.push(CompositeChoiceWork::NonReady {
                            role:   role.key,
                            target: None,
                            reason: CompositeChoiceReadiness::Stale,
                        });
                    }
                }
            }
        }

        let mut keys: Vec<_> = self
            .always_mounted_combo_box_editors
            .keys()
            .chain(self.composite_choice_desired.keys())
            .copied()
            .collect();
        keys.sort_by_key(|key| (key.row_id, key.column_id.raw()));
        keys.dedup();
        let current_manifest = self.composite_choice_revision == Some(provider_revision);
        for role in keys {
            let mounted = self.always_mounted_combo_box_editors.get(&role);
            let realized = current_manifest && self.composite_choice_desired.contains_key(&role);

            if let Some(mounted) = mounted {
                let Some(facts) = mounts.get(&role).filter(|facts| facts.target == mounted.target) else {
                    work.push(mounted.remove(role));
                    continue;
                };

                if current_manifest && !realized && !facts.pinned {
                    // A current viewport can end residency without making
                    // any claim about the underlying row's identity.
                    work.push(mounted.remove(role));
                    continue;
                }
            } else if !realized {
                work.push(CompositeChoiceWork::NonReady {
                    role,
                    target: None,
                    reason: CompositeChoiceReadiness::Stale,
                });
                continue;
            }

            if self.composite_choice_waiting_manifest.contains(&role) {
                continue;
            }

            let admission = read_current(role, realized);
            let spec = match admission {
                CompositeChoiceAdmission::Ready(spec) if current_manifest => spec,
                CompositeChoiceAdmission::Retired => {
                    if let Some(mounted) = mounted {
                        work.push(mounted.remove(role));
                    }
                    continue;
                }
                CompositeChoiceAdmission::Ready(_) | CompositeChoiceAdmission::NonReady(_) => {
                    let reason = match admission {
                        CompositeChoiceAdmission::NonReady(reason) => reason,
                        _ => CompositeChoiceReadiness::Stale,
                    };
                    work.push(CompositeChoiceWork::NonReady {
                        role,
                        target: mounted.map(|mounted| mounted.target.clone()),
                        reason,
                    });
                    continue;
                }
            };

            let Some(factory) = self.editor_factory.as_ref() else {
                work.push(CompositeChoiceWork::NonReady {
                    role,
                    target: mounted.map(|mounted| mounted.target.clone()),
                    reason: CompositeChoiceReadiness::Unavailable,
                });
                continue;
            };

            if let Some(mounted) = mounted {
                if mounted.target.family() != spec.family() {
                    work.push(CompositeChoiceWork::NonReady {
                        role,
                        target: Some(mounted.target.clone()),
                        reason: CompositeChoiceReadiness::Error,
                    });
                    continue;
                }

                work.push(CompositeChoiceWork::Sync {
                    role,
                    target: mounted.target.clone(),
                    spec,
                    factory: factory.clone(),
                });
            } else {
                let callback = on_commit.clone();
                let family = spec.family();
                let mut text_binding = None;
                let widget = match spec {
                    ResidentCellSpec::Choice(spec) => Some(factory.create_combo_box_editor(
                        &spec,
                        (role.row_id, role.column_id),
                        Box::new(move |value| callback(role, ResidentCellCommit::Choice(value))),
                    )),
                    ResidentCellSpec::DateTime(spec) => factory.create_date_time_editor(
                        &spec,
                        (role.row_id, role.column_id),
                        Box::new(move |value| callback(role, ResidentCellCommit::DateTime(value))),
                    ),
                    ResidentCellSpec::Text(spec) => {
                        let binding = Rc::new(RefCell::new(None));
                        let current = binding.clone();
                        text_binding = Some(binding);
                        factory.create_text_editor_with_affixes(
                            &spec.editor,
                            &spec.affixes,
                            (role.row_id, role.column_id),
                            Box::new(move |edit| {
                                let mount = current.borrow().clone();
                                if let Some(mount) = mount {
                                    callback(role, ResidentCellCommit::Text { mount, edit });
                                }
                            }),
                        )
                    }
                };
                let Some(widget) = widget else {
                    work.push(CompositeChoiceWork::NonReady {
                        role,
                        target: None,
                        reason: CompositeChoiceReadiness::Unavailable,
                    });
                    continue;
                };

                work.push(CompositeChoiceWork::Mount {
                    role,
                    key: self.composite_choice_desired[&role].widget_key.clone(),
                    widget,
                    family,
                    text_binding,
                });
            }
        }

        work
    }

    // Record owner-returned phase-two outcomes; tree/mount admission stays with the caller.
    pub(crate) fn settle_composite_choice(&mut self, settlement: CompositeChoiceSettlement) {
        match settlement {
            CompositeChoiceSettlement::Mounted { role, node, owner, target } => {
                self.always_mounted_combo_box_editors.insert(
                    role,
                    MountedCompositeChoice {
                        node,
                        owner,
                        target,
                        ready: true,
                    },
                );
                self.composite_choice_readiness.remove(&role);
            }
            CompositeChoiceSettlement::Synced { role, outcome } => {
                let ready = matches!(outcome, CompositeEditOutcome::Applied | CompositeEditOutcome::Unchanged);

                if let Some(mounted) = self.always_mounted_combo_box_editors.get_mut(&role) {
                    mounted.ready = ready;
                }

                if ready {
                    self.composite_choice_readiness.remove(&role);
                } else {
                    self.composite_choice_readiness.insert(role, CompositeChoiceReadiness::Unavailable);
                    if matches!(outcome, CompositeEditOutcome::Stale | CompositeEditOutcome::Retired) {
                        self.always_mounted_combo_box_editors.remove(&role);

                        self.composite_choice_waiting_manifest.insert(role);
                    }
                }
            }
            CompositeChoiceSettlement::Removed { role } => {
                self.always_mounted_combo_box_editors.remove(&role);
                self.composite_choice_readiness.remove(&role);
                self.composite_choice_waiting_manifest.remove(&role);
            }
            CompositeChoiceSettlement::Rejected { role, outcome } => {
                if matches!(outcome, CompositeEditOutcome::Stale | CompositeEditOutcome::Retired) {
                    self.always_mounted_combo_box_editors.remove(&role);
                    if !self.composite_choice_desired.contains_key(&role) {
                        self.composite_choice_waiting_manifest.remove(&role);
                        self.composite_choice_readiness.remove(&role);
                        return;
                    }
                }

                if let Some(mounted) = self.always_mounted_combo_box_editors.get_mut(&role) {
                    mounted.ready = false;
                }

                self.composite_choice_waiting_manifest.insert(role);
                self.composite_choice_readiness.insert(role, CompositeChoiceReadiness::Unavailable);
            }
            CompositeChoiceSettlement::NonReady { role, reason } => {
                if let Some(mounted) = self.always_mounted_combo_box_editors.get_mut(&role) {
                    mounted.ready = false;
                }

                if self.composite_choice_desired.contains_key(&role) || self.always_mounted_combo_box_editors.contains_key(&role) {
                    self.composite_choice_readiness.insert(role, reason);
                }
            }
        }
    }

    // Consume established readiness and supplied geometry without factory-property updates.
    pub(crate) fn layout_composite_choices(&self, cx: &mut LayoutContext<'_>, roles: &[CompositeChoiceRole]) {
        for (key, mounted) in &self.always_mounted_combo_box_editors {
            if cx.tree.widget_id_for_node(mounted.node) != Some(mounted.owner) || !mounted.target.valid(cx.tree) {
                continue;
            }

            let rect = roles
                .iter()
                .find(|role| role.key == *key && mounted.ready && mounted.target.ready(cx.tree))
                .map(|role| role.rect)
                .unwrap_or_else(RectF::zero);

            cx.layout_child(mounted.node, Constraints::tight(Size::new(rect.width, rect.height)));
            cx.set_child_rect(mounted.node, rect);
        }
    }

    #[cfg(test)]
    pub(crate) fn composite_choice_ready(&self, key: CompositeChoiceRoleKey) -> bool {
        self.always_mounted_combo_box_editors.get(&key).is_some_and(|mounted| mounted.ready)
    }

    #[cfg(test)]
    pub(crate) fn test_composite_choice_non_ready(&self, key: CompositeChoiceRoleKey) -> Option<CompositeChoiceReadiness> {
        self.composite_choice_readiness.get(&key).copied()
    }

    // Paint suppression predicate over stored pool/readiness state, not a fresh liveness grant.
    pub(crate) fn has_always_mounted_editor(&self, node_id: u64, column_id: ColumnId) -> bool {
        let key = (node_id, column_id);
        self.always_mounted_editors.contains_key(&key)
            || self
                .always_mounted_combo_box_editors
                .get(&CompositeChoiceRoleKey { row_id: node_id, column_id })
                // A policy-retired resident keeps its identity but has no
                // visible editor. Prospective editable roles are reserved by
                // the body; a readable nonediting cell returns to its painter.
                .is_some_and(|mounted| mounted.ready)
    }

    pub(crate) fn resident_family(&self, key: CompositeChoiceRoleKey) -> Option<ResidentCellFamily> {
        self.always_mounted_combo_box_editors.get(&key).map(|mounted| mounted.target.family())
    }

    pub(crate) fn resident_text_target_current(&self, key: CompositeChoiceRoleKey, mount: &crate::core::widget_tree::WidgetMountToken) -> bool {
        self.always_mounted_combo_box_editors.get(&key).is_some_and(|mounted| {
            mounted.ready && mounted.target == ResidentCellTarget::Text(mount.clone()) && !self.composite_choice_waiting_manifest.contains(&key)
        })
    }

    // Check stored revision/role/readiness/family only; permission and domain admission remain external.
    pub(crate) fn resident_commit_is_current(
        &self,
        key: CompositeChoiceRoleKey,
        family: ResidentCellFamily,
        provider_revision: crate::widgets::tabular_view::data_adapter::OrderRevision,
    ) -> bool {
        self.composite_choice_revision == Some(provider_revision)
            && self.composite_choice_desired.contains_key(&key)
            && self
                .always_mounted_combo_box_editors
                .get(&key)
                .is_some_and(|mounted| mounted.ready && mounted.target.family() == family)
    }

    pub(crate) fn park_always_mounted_editors_for_column(&mut self, cx: &mut LayoutContext<'_>, column_id: ColumnId) {
        for ((_, editor_column_id), mounted) in self.always_mounted_editors.iter() {
            if *editor_column_id == column_id {
                cx.set_child_rect(mounted.node, RectF::zero());
            }
        }

        for (key, mounted) in &self.always_mounted_combo_box_editors {
            if key.column_id == column_id {
                cx.set_child_rect(mounted.node, RectF::zero());
            }
        }
    }

    /// Borrows the requested on-demand edit session, if present.
    ///
    /// This is session state, not confirmation that an editor is mounted or focused.
    pub fn edit_session(&self) -> Option<&EditSession> {
        self.edit_session.as_ref()
    }

    /// Stores or clears raw requested session state.
    ///
    /// The consuming intent funnel preserves eligibility and identity consistency.
    /// Existing mounted-editor state changes only through explicit reconciliation;
    /// replacing a session does not itself rebind an already-mounted editor.
    pub fn set_edit_session(&mut self, session: Option<EditSession>) {
        self.edit_session = session;
    }

    /// Attempts the shared on-demand eligibility transition.
    ///
    /// Returns `false` without changes for a noneditable cell, Bool/ReadOnly/Badge
    /// value or an existing session. Otherwise stores the cell with both post-mount
    /// identities absent and returns `true`.
    ///
    /// The consumer supplies permission admission. Success creates session state only:
    /// it does not require a source/cache value or factory, mount an editor, grant
    /// focus/capture, or validate/commit a domain value.
    pub fn try_enter_edit(&mut self, row_id: u64, column_id: ColumnId, value: &PropertyValue, editable: bool) -> bool {
        if !editable {
            return false;
        }

        if matches!(value, PropertyValue::Bool(_) | PropertyValue::ReadOnly(_) | PropertyValue::Badge(_, _)) {
            return false;
        }

        // SPEC-HAL-260A INV-PE-SINGLE-EDIT refuses a new session while one is active.
        if self.edit_session.is_some() {
            return false;
        }

        self.set_edit_session(Some(EditSession {
            row_id,
            column_id,
            child_widget_id: None,
            editor_node_id: None,
        }));

        true
    }

    /// Copies the cell identity tracked for the mounted on-demand editor.
    ///
    /// It can remain present after requested session state is cleared and before
    /// reconciliation removes the child. This is not a fresh tree-liveness check.
    pub fn current_edit_cell(&self) -> Option<(u64, ColumnId)> {
        self.current_edit_cell
    }

    /// Tests whether the cell matches either requested session state or the tracked mounted-editor cell.
    ///
    /// Consumers use this to suppress inline paint across deferred removal; it grants
    /// no editor or input capability.
    pub fn is_edit_cell(&self, row_id: u64, column_id: ColumnId) -> bool {
        self.edit_session.as_ref().map(|s| (s.row_id, s.column_id)) == Some((row_id, column_id)) || self.current_edit_cell == Some((row_id, column_id))
    }

    /// Copies the stored raw cell-mode cursor.
    pub fn focus(&self) -> PeFocus {
        self.focus
    }

    /// Stores the cursor without validating its target or changing the last-data-column cache.
    ///
    /// The consuming focus/intent funnel owns those relationships and framework focus.
    pub fn set_focus(&mut self, focus: PeFocus) {
        self.focus = focus;
    }

    /// Copies the consumer-maintained last data-column identity.
    pub fn last_data_column(&self) -> Option<ColumnId> {
        self.last_data_column
    }

    /// Stores the last data-column identity without changing focus or validating the column.
    pub fn set_last_data_column(&mut self, col: Option<ColumnId>) {
        self.last_data_column = col;
    }

    /// Reconciles the tracked on-demand editor through the registered factory.
    ///
    /// Without a requested session, removes an existing tracked child. With a session
    /// and no current editor, uses a cached initial value and available factory to
    /// mount a child, record identities and request deferred focus. An existing child
    /// is not recreated merely because raw session identity changes.
    ///
    /// The editor sink currently passes every exit through and queues an
    /// [`EditOutcome`]. It does not call source validation or commit. The consumer
    /// revalidates outcomes and owns domain effects.
    ///
    /// Positions an existing editor only when its requested row is in the supplied
    /// window and a matching body slot exists. Off-window rows retain the existing
    /// mount and rectangle; this call does not invent cancellation or parking.
    ///
    /// # Panics
    ///
    /// Retains HTS geometry/borrow preconditions. A factory can panic for unsupported
    /// raw-session values that bypassed the ordinary eligibility funnel.
    pub fn reconcile_edit_session_owned(&mut self, cx: &mut LayoutContext<'_>, self_node_id: NodeId, visible_rows: &[VisibleRow]) {
        let session_snapshot: Option<(u64, ColumnId)> = self.edit_session.as_ref().map(|s| (s.row_id, s.column_id));

        let row_height = self.hts.borrow().row_height();
        // Keep the existing f32 scroll conversion and row-height-derived first index.
        let scroll_offset = self.hts.borrow().scroll_offset() as f32;
        let first_sorted = if row_height > 0.0 { (scroll_offset / row_height).floor() as usize } else { 0 };

        let body_slot_ids: Vec<ColumnId> = self.hts.borrow().column_layout().body_slots().map(|s| s.column_id).collect();

        // Reconcile the requested session against the currently tracked editor mount.
        // SPEC-HAL-260A INV-PE-TREE-DEFERRED defers editor removal from the exit callback to layout.
        if session_snapshot.is_none() {
            if let Some(node) = self.current_edit_node.take() {
                cx.tree.remove_node(node);
                self.current_edit_cell = None;
            }
        } else if self.current_edit_node.is_none() {
            let (row_id, column_id) = session_snapshot.unwrap();

            // Read initial value from the realized-cell cache (CMS-3);
            // CellSource is never queried at this phase.
            let initial_value: Option<PropertyValue> = self.realized_cell_value(row_id, column_id).map(|c| c.value.clone());

            if let Some(initial_value) = initial_value {
                // Capture the queue outside the CMS borrow. The current gate passes every exit;
                // the consumer later revalidates the record and owns domain validation/commit.
                let queue = self.edit_outcomes.clone();
                let cell = (row_id, column_id);
                let on_exit: Box<dyn Fn(EditExitReason, Option<PropertyValue>)> = Box::new(move |reason, value| {
                    if validate_or_pass(reason, &value) {
                        queue.borrow_mut().push_back(EditOutcome {
                            row: cell.0,
                            col: cell.1,
                            reason,
                            value,
                        });
                    }
                });

                // Construct via the registered factory. Without a factory the
                // session cannot mount; current_edit_node stays None.
                let widget: Option<Box<dyn Widget>> = self.editor_factory.as_ref().map(|factory| factory.create_editor(&initial_value, cell, on_exit));

                if let Some(widget) = widget {
                    // The key masks row identity to 48 bits and body-slot ordinal to 15 bits.
                    // Tag bit one separates this encoding from disclosure keys; masked values can collide.
                    let slot_idx = body_slot_ids.iter().position(|&id| id == column_id).unwrap_or(0);
                    let key_u64 = ((row_id & 0x0000_FFFF_FFFF_FFFF) << 16) | ((slot_idx as u64 & 0x7FFF) << 1) | 1;
                    let key = Some(WidgetKey::U64(key_u64));
                    let child = cx.tree.add_child(self_node_id, widget, key, 0);
                    if let Err(refusal) = cx.tree.qualify_cell_editor(self_node_id, child, row_id, column_id) {
                        tracing::warn!(?refusal, row_id, ?column_id, "HAL391 cell editor remains standalone");
                    }

                    self.current_edit_node = Some(child);
                    self.current_edit_cell = Some((row_id, column_id));

                    // Populate session's post-mount identity fields.
                    let widget_id = cx.tree.widget_id_for_node(child);
                    if let Some(session) = self.edit_session.as_mut() {
                        session.editor_node_id = Some(child);
                        session.child_widget_id = widget_id;
                    }

                    // Request deferred focus; the framework retains capture settlement.
                    cx.tree.deferred_focus = Some(child);
                }
            }
        }

        // Position only a current visible row/slot match. An off-window editor keeps
        // its existing mount and rectangle; this branch does not cancel or park it.
        let slot_geom: HashMap<ColumnId, (f32, f32)> = self.hts.borrow().column_layout().body_slots().map(|s| (s.column_id, (s.x, s.width))).collect();

        if let Some(editor_node) = self.current_edit_node {
            if let Some((row_id, column_id)) = session_snapshot {
                let vi = visible_rows.iter().position(|vr| vr.node_id == row_id);
                let slot_data = slot_geom.get(&column_id);
                if let (Some(vi), Some((slot_x, slot_width))) = (vi, slot_data) {
                    let editor_constraints = Constraints::tight(Size::new(*slot_width, row_height));
                    cx.layout_child(editor_node, editor_constraints);
                    let by = (first_sorted + vi) as f32 * row_height;
                    cx.set_child_rect(editor_node, RectF::new(*slot_x, by, *slot_width, row_height));
                }
            }
        }
    }
}

impl Default for CellMechanicsSubstrate {
    /// Creates a fresh shared HTS and delegates to [`new`](Self::new).
    fn default() -> Self {
        Self::new(Rc::new(RefCell::new(HierarchicalTabularSubstrate::new())))
    }
}

// The current sink passes every exit; the consumer owns domain validation and commit.
fn validate_or_pass(_reason: EditExitReason, _value: &Option<PropertyValue>) -> bool {
    true
}

#[cfg(test)]
mod try_enter_edit_tests {
    use super::CellMechanicsSubstrate;
    use crate::{
        engines::cell_source::{PropertyValue, Severity},
        model::tabular::column::ColumnId,
    };

    #[test]
    fn declines_when_not_editable() {
        let mut cms = CellMechanicsSubstrate::default();
        let col = ColumnId::new();
        assert!(!cms.try_enter_edit(1, col, &PropertyValue::Integer(5), false));
        assert!(cms.edit_session().is_none());
    }

    #[test]
    fn declines_non_editor_value_types() {
        let col = ColumnId::new();

        let mut cms = CellMechanicsSubstrate::default();
        assert!(!cms.try_enter_edit(1, col, &PropertyValue::Bool(true), true));
        assert!(cms.edit_session().is_none());

        let mut cms = CellMechanicsSubstrate::default();
        let ro = PropertyValue::ReadOnly(Box::new(PropertyValue::Integer(5)));
        assert!(!cms.try_enter_edit(1, col, &ro, true));
        assert!(cms.edit_session().is_none());

        let mut cms = CellMechanicsSubstrate::default();
        let badge = PropertyValue::Badge("status".to_string(), Severity::Info);
        assert!(!cms.try_enter_edit(1, col, &badge, true));
        assert!(cms.edit_session().is_none());
    }

    #[test]
    fn enters_for_editable_editor_value() {
        let mut cms = CellMechanicsSubstrate::default();
        let col = ColumnId::new();
        assert!(cms.try_enter_edit(7, col, &PropertyValue::Integer(5), true));
        assert!(cms.edit_session().map(|s| (s.row_id, s.column_id)) == Some((7, col)));
    }

    #[test]
    fn rejects_second_session_while_active() {
        let mut cms = CellMechanicsSubstrate::default();
        let col = ColumnId::new();
        let col2 = ColumnId::new();
        assert!(cms.try_enter_edit(7, col, &PropertyValue::Integer(5), true));
        // Second attempt while a session is active is rejected; the
        // existing session is untouched (INV-PE-SINGLE-EDIT).
        assert!(!cms.try_enter_edit(9, col2, &PropertyValue::String("x".to_string()), true));
        assert!(cms.edit_session().map(|s| (s.row_id, s.column_id)) == Some((7, col)));
    }
}

#[cfg(test)]
mod drag_reorder_editor_parking_tests {
    use super::{
        CellMechanicsSubstrate, CompositeChoiceAdmission, CompositeChoiceIdentity, CompositeChoiceMountFacts, CompositeChoiceReadiness, CompositeChoiceRoleKey,
        CompositeChoiceSettlement, CompositeChoiceWork, ResidentCellFamily, ResidentCellSpec, ResidentCellTarget,
    };
    use crate::{
        core::{
            composite_text_edit::CompositeEditOutcome,
            layout::{Constraints, LayoutResult},
            math::{RectF, Size},
            paint::{Color, PaintSink, TextBackgroundSpan},
            rect_authority::LayoutAuthorityGuard,
            text_engine::{GlyphRun, TextEngine, TextMetrics},
            theme::Theme,
            widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
            widget_tree::{NodeId, WidgetKey, WidgetTree},
        },
        engines::cell_source::{Cell, ComboBoxCellEditorSpec, PropertyValue},
        model::tabular::column::ColumnId,
        utils::id::WidgetInternalId,
        widgets::tabular_view::data_adapter::OrderRevision,
    };
    use std::{collections::HashMap, rc::Rc};

    struct NullTextEngine;

    impl TextEngine for NullTextEngine {
        fn measure(&mut self, text: &str, font_size: f32) -> (f32, f32) {
            (text.len() as f32 * font_size * 0.5, font_size)
        }

        fn metrics(&mut self, _text: &str, font_size: f32) -> TextMetrics {
            TextMetrics {
                ascent:      font_size * 0.8,
                descent:     font_size * 0.2,
                line_gap:    0.0,
                line_height: font_size,
            }
        }

        fn shape(&mut self, text: &str, font_size: f32) -> GlyphRun {
            GlyphRun {
                binding: None,
                clusters: Vec::new(),
                glyphs: Vec::new(),
                width: text.len() as f32 * font_size * 0.5,
                height: font_size,
                text: text.to_string(),
                font_size,
                ascent: font_size * 0.8,
                descent: font_size * 0.2,
            }
        }

        fn draw(&mut self, _run: &GlyphRun, _x: f32, _y: f32, _color: Color, _z_index: crate::core::paint::ZIndex, _sink: &mut dyn PaintSink) {}

        fn draw_with_backgrounds(
            &mut self,
            run: &GlyphRun,
            x: f32,
            y: f32,
            color: Color,
            _backgrounds: Vec<TextBackgroundSpan>,
            z_index: crate::core::paint::ZIndex,
            sink: &mut dyn PaintSink,
        ) {
            self.draw(run, x, y, color, z_index, sink);
        }
    }

    struct FixedWidget {
        id: WidgetInternalId,
    }

    impl FixedWidget {
        fn new() -> Self {
            Self { id: WidgetInternalId::new() }
        }
    }

    impl WidgetDowncast for FixedWidget {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for FixedWidget {
        fn id(&self) -> WidgetInternalId {
            self.id
        }

        fn layout(&mut self, _cx: &mut LayoutContext, _constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
            LayoutResult::fit(Size::new(10.0, 10.0))
        }

        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}
    }

    #[test]
    fn parks_only_editors_in_dragged_column() {
        let mut cms = CellMechanicsSubstrate::default();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(FixedWidget::new()), None, 0);
        let dragged_col = ColumnId::new();
        let stable_col = ColumnId::new();
        let make_choice = || crate::widgets::combo_box::ComboBox::simple_with_values(vec![("A".into(), "A".into())]);
        let dragged_child = tree.add_child(root, Box::new(make_choice()), None, 0);
        let stable_child = tree.add_child(root, Box::new(make_choice()), None, 0);
        for (column_id, node) in [(dragged_col, dragged_child), (stable_col, stable_child)] {
            let owner = tree.widget_id_for_node(node).unwrap();
            cms.settle_composite_choice(CompositeChoiceSettlement::Mounted {
                role: CompositeChoiceRoleKey { row_id: 1, column_id },
                node,
                owner,
                target: ResidentCellTarget::Choice(tree.composite_editor_id(owner).unwrap()),
            });
        }

        let theme = Theme::default();
        let mut text_engine = NullTextEngine;
        let _guard = LayoutAuthorityGuard::enter();
        {
            let mut cx = LayoutContext::new(&mut tree, &mut text_engine, &theme);
            cx.set_child_rect(dragged_child, RectF::new(12.0, 8.0, 80.0, 24.0));
            cx.set_child_rect(stable_child, RectF::new(92.0, 8.0, 80.0, 24.0));
            cms.park_always_mounted_editors_for_column(&mut cx, dragged_col);
        }

        assert_eq!(tree.get_rect(dragged_child), Some(RectF::zero()));
        assert_eq!(tree.get_rect(stable_child), Some(RectF::new(92.0, 8.0, 80.0, 24.0)));
    }

    fn choice_identity(row_id: u64, column_id: ColumnId) -> CompositeChoiceIdentity {
        CompositeChoiceIdentity {
            key:        CompositeChoiceRoleKey { row_id, column_id },
            widget_key: WidgetKey::U64(row_id),
        }
    }

    #[test]
    fn readable_choice_policy_retirement_releases_paint_claim_and_reuses_resident() {
        let mut cms = CellMechanicsSubstrate::default();
        cms.set_editor_factory(Box::new(crate::widgets::cell_editor_factory::DefaultCellEditorFactory::new()));
        let role = choice_identity(1, ColumnId::new());
        let work = cms.collect_composite_choice_identities(
            Some((OrderRevision(1), HashMap::from([(role.key, role.clone())]))),
            OrderRevision(1),
            &HashMap::new(),
            |_, _| CompositeChoiceAdmission::Ready(choice_spec("High")),
            Rc::new(|_, _| {}),
        );
        let CompositeChoiceWork::Mount { widget, key, .. } = work.into_iter().next().unwrap() else {
            panic!("initial Choice mount")
        };
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(FixedWidget::new()), None, 0);
        let node = tree.add_child(root, widget, Some(key), 0);
        let owner = tree.widget_id_for_node(node).unwrap();
        let target = ResidentCellTarget::Choice(tree.composite_editor_id(owner).unwrap());
        cms.settle_composite_choice(CompositeChoiceSettlement::Mounted {
            role: role.key,
            node,
            owner,
            target: target.clone(),
        });
        let mounts = HashMap::from([(
            role.key,
            CompositeChoiceMountFacts {
                target: target.clone(),
                pinned: false,
            },
        )]);
        assert!(cms.has_always_mounted_editor(role.key.row_id, role.key.column_id));
        let work = cms.collect_composite_choice_identities(
            None,
            OrderRevision(1),
            &mounts,
            |_, _| CompositeChoiceAdmission::NonReady(CompositeChoiceReadiness::PolicyDenied),
            Rc::new(|_, _| {}),
        );
        assert!(
            matches!(work.as_slice(), [CompositeChoiceWork::NonReady { role: key, target: Some(_), reason: CompositeChoiceReadiness::PolicyDenied }] if *key == role.key)
        );
        cms.settle_composite_choice(CompositeChoiceSettlement::NonReady {
            role:   role.key,
            reason: CompositeChoiceReadiness::PolicyDenied,
        });
        assert!(!cms.composite_choice_ready(role.key));
        assert!(target.valid(&tree));
        assert_eq!(cms.resident_family(role.key), Some(ResidentCellFamily::Choice));
        assert!(
            !cms.has_always_mounted_editor(role.key.row_id, role.key.column_id),
            "a retained but nonready Choice has no visible editor; the readable cell painter owns its caption"
        );
        let work = cms.collect_composite_choice_identities(
            None,
            OrderRevision(1),
            &mounts,
            |_, _| CompositeChoiceAdmission::Ready(choice_spec("High")),
            Rc::new(|_, _| {}),
        );
        assert!(matches!(work.as_slice(), [CompositeChoiceWork::Sync { target: current, .. }] if current == &target));
        cms.settle_composite_choice(CompositeChoiceSettlement::Synced {
            role:    role.key,
            outcome: CompositeEditOutcome::Unchanged,
        });
        assert!(cms.has_always_mounted_editor(role.key.row_id, role.key.column_id));
        assert_eq!(tree.widget_id_for_node(node), Some(owner));
    }

    fn choice_spec(value: &str) -> ResidentCellSpec {
        ResidentCellSpec::Choice(ComboBoxCellEditorSpec {
            current_value: value.into(),
            options:       vec![("Current".into(), "current".into())],
        })
    }

    #[test]
    fn composite_editor_choice_current_value_and_pending_role_are_independent() {
        let mut cms = CellMechanicsSubstrate::default();
        cms.set_editor_factory(Box::new(crate::widgets::cell_editor_factory::DefaultCellEditorFactory::new()));
        let column = ColumnId::new();
        let ready = choice_identity(1, column);
        let pending = choice_identity(2, column);
        cms.realized_cell_values
            .insert((1, column), Some(Cell::new(PropertyValue::String("old-cache".into()), true)));
        let work = cms.collect_composite_choice_identities(
            Some((OrderRevision(1), HashMap::from([(ready.key, ready.clone()), (pending.key, pending.clone())]))),
            OrderRevision(1),
            &HashMap::new(),
            |role, _| {
                if role == ready.key {
                    CompositeChoiceAdmission::Ready(choice_spec("current"))
                } else {
                    CompositeChoiceAdmission::NonReady(CompositeChoiceReadiness::Pending)
                }
            },
            Rc::new(|_, _| {}),
        );
        assert_eq!(work.len(), 2);
        let mut saw_ready = false;
        let mut saw_pending = false;
        for operation in work {
            match operation {
                CompositeChoiceWork::Mount { role, widget, .. } => {
                    assert_eq!(role, ready.key);
                    let choice = widget.as_any().downcast_ref::<crate::widgets::combo_box::ComboBox>().unwrap();
                    assert_eq!(choice.input_text(), "current");
                    saw_ready = true;
                }
                CompositeChoiceWork::NonReady {
                    role,
                    target: None,
                    reason: CompositeChoiceReadiness::Pending,
                } => {
                    assert_eq!(role, pending.key);
                    saw_pending = true;
                }
                _ => panic!("ready and pending roles must settle independently"),
            }
        }
        assert!(saw_ready && saw_pending);
    }

    #[test]
    fn composite_editor_choice_stale_manifest_cannot_rebind_or_stop_live_sync() {
        let mut cms = CellMechanicsSubstrate::default();
        cms.set_editor_factory(Box::new(crate::widgets::cell_editor_factory::DefaultCellEditorFactory::new()));
        let column = ColumnId::new();
        let live = choice_identity(1, column);
        let stale = choice_identity(2, column);
        let work = cms.collect_composite_choice_identities(
            Some((OrderRevision(2), HashMap::from([(live.key, live.clone())]))),
            OrderRevision(2),
            &HashMap::new(),
            |_, _| CompositeChoiceAdmission::Ready(choice_spec("current")),
            Rc::new(|_, _| {}),
        );
        let CompositeChoiceWork::Mount { widget, key, .. } = work.into_iter().next().unwrap() else {
            panic!("fresh requested role must be installed by the tree owner");
        };
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(FixedWidget::new()), None, 0);
        let node = tree.add_child(root, widget, Some(key), 0);
        let owner = tree.widget_id_for_node(node).unwrap();
        let target = ResidentCellTarget::Choice(tree.composite_editor_id(owner).unwrap());
        cms.settle_composite_choice(CompositeChoiceSettlement::Mounted {
            role: live.key,
            node,
            owner,
            target: target.clone(),
        });
        let work = cms.collect_composite_choice_identities(
            Some((OrderRevision(1), HashMap::from([(stale.key, stale.clone())]))),
            OrderRevision(2),
            &HashMap::from([(live.key, CompositeChoiceMountFacts { target, pinned: false })]),
            |_, _| CompositeChoiceAdmission::Ready(choice_spec("new-current")),
            Rc::new(|_, _| {}),
        );
        assert!(work.iter().any(|operation| matches!(operation,
            CompositeChoiceWork::Sync { role, spec: ResidentCellSpec::Choice(spec), .. } if *role == live.key && spec.current_value == "new-current")));
        assert!(work.iter().any(|operation| matches!(operation,
            CompositeChoiceWork::NonReady { role, target: None, reason: CompositeChoiceReadiness::Stale } if *role == stale.key)));
        assert!(
            !work
                .iter()
                .any(|operation| matches!(operation, CompositeChoiceWork::Mount { .. } | CompositeChoiceWork::Remove { .. }))
        );
        assert!(cms.composite_choice_ready(live.key));
    }
}
