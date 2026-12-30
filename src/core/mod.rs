mod scene_frame_guard;
mod widget_availability;

pub mod action_palette_modal;
pub mod animation;

/// Application startup, screens and their lifecycle.
///
/// Start with the greeting in [`App`](crate::core::app::App). A [`View`](crate::core::composition::View)
/// implements [`Screen`](crate::core::app::Screen) and can go straight into [`App::run`](crate::core::app::App::run).
pub mod app;

pub mod appearance;
pub mod authority;
pub mod composite_text_edit;
pub mod composition;
pub mod deferred_wiring;
pub mod drag_drop;
pub mod editing;
pub mod editing_history;
pub mod event;
pub mod event_router;
pub mod focus_authority;
pub mod frame_projection_binding_registry;
pub mod frame_realization;
pub mod glyph_quad;
pub mod hit_test;
pub mod icon;
pub mod icon_builder;
pub mod icon_palette;
pub mod icons;
pub mod input_fusion;
pub mod input_projection;
#[cfg(feature = "inspector")]
pub mod inspector;
pub mod interaction_fuzz;
pub mod layout;
pub mod layout_transition;
pub mod lifecycle;
pub mod math;
pub mod navigation_application;
pub mod navigation_domain_router;
pub mod navigation_orchestrator;
pub mod ordered_selection;
pub mod overlay_domain_coordinator;
pub mod overlay_root;
pub mod paint;
pub mod paragraph;
pub mod popup;
pub mod presentation;
pub mod rect_authority;
pub mod relative_pointer;
pub(crate) mod relative_pointer_authority;
pub mod resize_settling;
pub mod scene;
pub mod scene_diff;
pub mod scene_identity;
pub mod scheduler;
pub mod scroll_container;
pub mod scroll_link;
pub mod scroll_state;
pub mod series;
pub mod signal_bus;
pub mod sliding_window;
pub mod style;
pub mod svg_import;
pub mod svg_path;
pub mod text_affixes;
pub mod text_edit_delegate;
pub mod text_edit_policy;
pub mod text_engine;
pub mod text_linebreaker;
pub mod text_selection;
pub mod text_shaper;
pub mod theme;
pub mod transition;
pub mod widget;
pub mod widget_tree;
