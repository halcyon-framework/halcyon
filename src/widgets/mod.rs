// RFC-HAL-011 Tier-1 Widgets v2.0
// Canonical: FlexRow/FlexColumn, Container, Panel, Label, Button, Divider, ScrollArea
// Spacers: FixedSpacer, FlexSpacer
// Tier-2: FlowGrid

pub mod action_palette;
pub mod button;
pub mod container;
pub mod divider;
pub mod fixed_spacer;
pub mod flex;
pub mod flex_spacer;
pub mod flow_grid;
pub mod label;
pub mod legend;
pub mod panel;
pub mod screen_host;
pub mod scroll_area;
pub mod scrollbar;
pub mod text_block;

// RFC-HAL-020 Stage 6: Action Palette Widget
pub use action_palette::ActionPalette;
