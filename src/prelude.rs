pub use crate::core::{app::*, event::UiInteractionPolicy, layout::*, scene::*};
// Paint types for widget APIs (Color, RoundedCorners, etc.)
// Must come after scene::* to shadow scene::Color with paint::Color
pub use crate::core::paint::{Color, LAYER_CONTENT, LAYER_FOCUS, LAYER_OVERLAY, LAYER_SCROLLBAR, RoundedCorners};
// Text placement invariants: canonical helpers for text Y positioning
pub use crate::{
    core::{
        text_engine::{text_top_y_centered, text_top_y_in_rect},
        widget::*,
    },
    widgets::*,
};

// Export macros.
// Because macros defined with #[macro_export] live in the crate root namespace,
// we re-export the module to give users a discoverable path.
pub use crate::core::macros::*;
