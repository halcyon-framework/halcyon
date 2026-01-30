// RFC-HAL-011 Tier-1 Widgets v2.0
// Canonical: FlexRow/FlexColumn, Container, Panel, Label, Button, Divider, ScrollArea
// Spacers: FixedSpacer, FlexSpacer
// Tier-2: FlowGrid
//
// =============================================================================
// GEOMETRY AUTHORITY ENFORCEMENT
// =============================================================================
// Framework widgets may NOT introduce new geometry literals.
// Any new geometry requires:
//   - A theme token (spacing, radii, borders, geometry.*), OR
//   - An explicit INV-* invariant comment justifying the literal
// Demo/test widgets (list/demo.rs) are exempt from this rule.
// See theme.rs GEOMETRY-AUDIT-STATUS for audit closure marker.
// =============================================================================

pub mod action_palette;
pub mod button;
pub mod checkbox;
pub mod container;
pub mod divider;
pub mod fixed_spacer;
pub mod flex;
pub mod flex_spacer;
pub mod flow_grid;
pub mod label;
pub mod legend;
pub mod list;
pub mod list2;
pub mod list_interaction_policy;
pub mod list_item;
pub mod list_state;
pub mod list_view;
pub mod panel;
pub mod radio_button;
pub mod radio_group;
pub mod radio_group_widget;
pub mod screen_host;
pub mod scroll_area;
pub mod scrollbar;
pub mod tabular_view;
pub mod text_area;
pub mod text_block;
pub mod text_document;
pub mod text_edit;
pub mod text_field;
pub mod text_layout_cache;
pub mod text_widget_test_harness;

// RFC-HAL-020 Stage 6: Action Palette Widget
pub use action_palette::ActionPalette;

// RFC-HAL-179–185: ListView
pub use list_view::{
    ListView, ListViewActivateIntent, ListViewConfig, ListViewReorderIntent, ListViewResizeIntent,
    ListViewSelectionIntent, ListViewSortIntent,
};

// RFC-HAL-130/131: RadioGroup
pub use radio_group_widget::RadioGroupId;
