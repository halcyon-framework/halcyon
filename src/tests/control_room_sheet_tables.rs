//! Actual example residency at the private pre-layout preparation boundary.

#[path = "../../examples/control_room/main.rs"]
#[allow(dead_code)]
mod actual_control_room;

use crate::{
    core::{
        app::RetainedSceneTestHarness,
        event::{InteractionDomains, WindowId},
        event_router::EventRouter,
        icons::builtin_registry,
        layout::Constraints,
        math::Size,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
};

#[test]
fn control_room_sheet03_all_numeric_rows_retain_input_geometry_and_identity_across_palettes() {
    // Resident preparation is private; compile the actual example only with
    // cargo test --locked --lib --features test-harness -- control_room_sheet03_all_numeric_rows_retain_input_geometry_and_identity_across_palettes
    let mut router = EventRouter::new();
    let mut domains = InteractionDomains::new();
    let mut text = FontManagerTextEngine::new();
    let mut frames = RetainedSceneTestHarness::new_at_scale(2.0);
    let icons = builtin_registry();
    let mut frame_time_ms = 0;

    actual_control_room::assert_sheet03_numeric_rows(|tree, root, theme| {
        tree.process_composite_choice_work(&mut router, domains.primary_state_mut(), &mut text, frame_time_ms);
        frames.frame_with_appearance(tree, root, Constraints::tight(Size::new(1400.0, 240.0)), theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        frame_time_ms += 16;
    });
}
