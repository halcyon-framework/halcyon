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

#[test]
fn control_preview_actual_command_keeps_its_real_symbol_extent() {
    // Button's framework publication is private. Keep the actual example
    // construction and symbol assertions single-sourced at this normal owner.
    // cargo test --locked --lib --features test-harness -- control_preview_actual_command
    let domains = InteractionDomains::new();
    let mut text = FontManagerTextEngine::new();
    let mut frames = RetainedSceneTestHarness::new_at_scale(2.0);
    let icons = builtin_registry();
    actual_control_room::assert_square_command_symbol(|tree, root, theme| {
        frames
            .frame_with_appearance(tree, root, Constraints::tight(Size::new(26.0, 26.0)), theme, &mut text, &icons, &domains, WindowId::PRIMARY)
            .scene_root
    });
}

#[test]
fn control_preview_actual_consumers_keep_all_density_inputs_and_admitted_text() {
    // The actual example stays single-sourced. This owner supplies the ordinary
    // frame and qualified paste boundary, unavailable to external example tests.
    let mut frames = RetainedSceneTestHarness::new_at_scale(2.0);
    let icons = builtin_registry();
    let mut frame_time_ms = 0;
    let mut previous_root = None;
    let mut previous_theme: Option<crate::core::theme::Theme> = None;
    actual_control_room::assert_preview_consumer_inputs(
        |tree, root, theme, router, domains, text| {
            if previous_root == Some(root)
                && let Some(previous) = &previous_theme
                && previous != theme
            {
                tree.invalidate_theme(root, previous, theme);
            }

            previous_root = Some(root);
            previous_theme = Some(theme.clone());
            tree.process_composite_choice_work(router, domains.primary_state_mut(), text, frame_time_ms);
            frames.advance_transition_time(frame_time_ms as f64 / 1000.0);
            let result =
                frames.frame_with_appearance(tree, root, Constraints::tight(Size::new(1920.0, 1016.0)), theme, text, &icons, domains, WindowId::PRIMARY);
            crate::core::app::post_layout_populate_input_projections(tree);
            frame_time_ms += 16;
            result.scene_root
        },
        |tree, root, router, domains, text, value| {
            let request = crate::core::event_router::browser_paste::BrowserPasteTarget::qualify(tree, domains, WindowId::PRIMARY, root)
                .unwrap()
                .with_text(value.to_owned())
                .unwrap();
            router.route_browser_paste(tree, domains, root, request, text, None).unwrap();
        },
    );
}
