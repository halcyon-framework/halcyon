//! Functional pane composition and window-local settled divider preferences.

use halcyon::{
    core::{
        composition::{mount, split_pane, widget},
        layout::{Alignment, Axis, FlexParams},
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    widgets::{
        flex::Flex,
        split_pane::{SplitPane, SplitPaneDividerVisibility, SplitPaneInteractionPolicy, SplitPaneRatios},
    },
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Divider {
    ConsoleInspector,
    ConsoleTable,
    ConsoleTelemetry,
    ConsoleAssets,
    RowsParameters,
    RowsValidation,
    FormsGrouped,
    FormsDialogs,
    AnatomyColumns,
    AnatomyControls,
    AnatomyCells,
    AnatomyMenus,
    AnatomyWorkbench,
    WorkbenchEquipment,
    DensityComparisons,
    DensityGrouping,
    DensityMeasurements,
    GroupingDepth,
}

#[derive(Clone, Default)]
pub(crate) struct Preferences(Rc<RefCell<BTreeMap<Divider, SplitPaneRatios>>>);

#[derive(Default)]
pub(crate) struct Panes {
    preferences: Preferences,
    mounted:     Vec<(Divider, WidgetHandle<SplitPane>)>,
}

impl Panes {
    pub fn new(preferences: Preferences) -> Self {
        Self {
            preferences,
            mounted: Vec::new(),
        }
    }

    pub fn split(&mut self, tree: &mut WidgetTree, parent: NodeId, id: Divider, axis: Axis, reference: (f32, f32), minimum: (f32, f32)) -> (NodeId, NodeId) {
        let body = || widget(Flex::column().with_align_items(Alignment::Stretch)).capture();
        let mut recipe = split_pane(axis, body(), body())
            .initial_ratio(reference.0 / (reference.0 + reference.1))
            .leading_min(minimum.0)
            .trailing_min(minimum.1)
            .with_compact_gutter(true)
            .with_interaction_policy(SplitPaneInteractionPolicy {
                divider_visibility: SplitPaneDividerVisibility::Always,
            })
            .with_flex(FlexParams::new(1.0, 1.0, 1.0));
        if let Some(ratios) = self.preferences.0.borrow().get(&id).copied() {
            recipe = recipe.with_preferred_ratios(ratios);
        }
        let (handle, (leading, trailing)) = mount(tree, parent, recipe.capture()).expect("ordinary functional pane split");
        self.mounted.push((id, handle));
        (tree.resolve_widget(&leading).expect("leading pane"), tree.resolve_widget(&trailing).expect("trailing pane"))
    }

    /// Capture settled values at navigation, before any of these mounts retire.
    pub fn remember(&self, tree: &WidgetTree) {
        let mut preferences = self.preferences.0.borrow_mut();
        for (id, handle) in &self.mounted {
            let ratios = tree
                .read_widget(handle, SplitPane::preferred_ratios)
                .expect("current pane mount")
                .expect("authored finite pane ratios");
            preferences.insert(*id, ratios);
        }
    }
}
