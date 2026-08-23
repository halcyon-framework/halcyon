use halcyon::core::event::{KeyCode, KeyEvent, KeyboardAuthorityMode, Modifiers};
use halcyon::three_d::{
    CameraNavigationController3, CameraNavigationMode3, CameraNavigationPolicy3,
    CameraNavigationPolicyDescriptor3, CameraPointerGesture3, CameraState3, FlyKeyBindings3,
    OrthographicProjection, PerspectiveProjection, Projection3, WorldPoint3,
};

fn perspective() -> Projection3 {
    PerspectiveProjection::try_finite(55.0_f32.to_radians(), 0.1, 100.0)
        .unwrap()
        .into()
}

fn orthographic() -> Projection3 {
    OrthographicProjection::try_new(5.0, 0.1, 100.0)
        .unwrap()
        .into()
}

fn state(projection: Projection3) -> CameraState3 {
    CameraState3::try_orbit(
        WorldPoint3::try_new(0.0, 0.0, -3.0).unwrap(),
        0.0,
        0.0,
        3.8,
        projection,
    )
    .unwrap()
}

fn controller(mode: CameraNavigationMode3) -> CameraNavigationController3 {
    CameraNavigationController3::try_new(
        state(perspective()),
        CameraNavigationPolicy3::default(),
        mode,
    )
    .unwrap()
}

fn key(key_code: KeyCode, is_down: bool, is_repeat: bool) -> KeyEvent {
    KeyEvent {
        key_code,
        is_down,
        is_repeat,
        modifiers: Modifiers::default(),
        text: None,
    }
}

fn distance(a: WorldPoint3, b: WorldPoint3) -> f64 {
    ((a.x() - b.x()).powi(2) + (a.y() - b.y()).powi(2) + (a.z() - b.z()).powi(2)).sqrt()
}

fn assert_point_close(actual: WorldPoint3, expected: WorldPoint3, tolerance: f64) {
    assert!((actual.x() - expected.x()).abs() <= tolerance);
    assert!((actual.y() - expected.y()).abs() <= tolerance);
    assert!((actual.z() - expected.z()).abs() <= tolerance);
}

#[test]
fn three_d_navigation_orbit_rotate_pan_and_dolly_preserve_camera_only_ownership() {
    let source = include_str!("../src/three_d/navigation.rs");
    for forbidden_owner in [
        "ModelState",
        "RenderSnapshot",
        "Viewport3D",
        "EventContext",
        "Instant",
        "Timeline",
    ] {
        assert!(
            !source.contains(forbidden_owner),
            "navigation must not acquire {forbidden_owner} authority"
        );
    }

    let mut navigation = controller(CameraNavigationMode3::Orbit);
    let initial = navigation.state();
    navigation
        .begin_pointer_gesture(CameraPointerGesture3::RotateOrLook, (100.0, 100.0))
        .unwrap();
    assert!(navigation.pointer_moved((124.0, 88.0)).unwrap());
    navigation.end_pointer_gesture();
    assert_ne!(navigation.state().pose(), initial.pose());
    assert_eq!(navigation.state().orbit_target(), initial.orbit_target());

    let before_pan = navigation.state();
    navigation
        .begin_pointer_gesture(CameraPointerGesture3::Pan, (50.0, 50.0))
        .unwrap();
    assert!(navigation.pointer_moved((70.0, 63.0)).unwrap());
    navigation.end_pointer_gesture();
    assert_ne!(navigation.state().position(), before_pan.position());
    assert_ne!(navigation.state().orbit_target(), before_pan.orbit_target());
    assert!(
        (distance(
            navigation.state().position(),
            navigation.state().orbit_target()
        ) - navigation.state().orbit_distance())
        .abs()
            < 0.000_001
    );

    let before_dolly = navigation.state().orbit_distance();
    assert!(navigation.scroll(1.0).unwrap());
    assert!(navigation.state().orbit_distance() < before_dolly);
}

#[test]
fn three_d_navigation_orthographic_wheel_changes_zoom_span_without_moving_pose() {
    let mut navigation = CameraNavigationController3::try_new(
        state(orthographic()),
        CameraNavigationPolicy3::default(),
        CameraNavigationMode3::Orbit,
    )
    .unwrap();
    let before = navigation.state();

    assert!(navigation.scroll(1.0).unwrap());
    assert_eq!(navigation.state().pose(), before.pose());
    let Projection3::Orthographic(after_projection) = navigation.state().projection() else {
        panic!("orthographic projection changed kind");
    };
    let Projection3::Orthographic(before_projection) = before.projection() else {
        unreachable!();
    };
    assert!(after_projection.vertical_span() < before_projection.vertical_span());
    assert_eq!(after_projection.near(), before_projection.near());
    assert_eq!(after_projection.far(), before_projection.far());
}

#[test]
fn three_d_navigation_held_fly_motion_is_cadence_independent() {
    let mut sixty_hz = controller(CameraNavigationMode3::Fly);
    let mut one_twenty_hz = sixty_hz.clone();
    let forward = key(KeyCode::Character('w'), true, false);
    assert!(sixty_hz.handle_key_event(&forward, KeyboardAuthorityMode::Capture));
    assert!(one_twenty_hz.handle_key_event(&forward, KeyboardAuthorityMode::Capture));

    for _ in 0..60 {
        assert!(sixty_hz.advance(1.0 / 60.0).unwrap());
    }
    for _ in 0..120 {
        assert!(one_twenty_hz.advance(1.0 / 120.0).unwrap());
    }

    assert_point_close(
        sixty_hz.state().position(),
        one_twenty_hz.state().position(),
        0.000_01,
    );
    assert_point_close(
        sixty_hz.state().orbit_target(),
        one_twenty_hz.state().orbit_target(),
        0.000_01,
    );
}

#[test]
fn three_d_navigation_key_repeat_never_adds_motion_and_key_up_stops_updates() {
    let mut navigation = controller(CameraNavigationMode3::Fly);
    let down = key(KeyCode::Character('w'), true, false);
    let repeat = key(KeyCode::Character('w'), true, true);
    let up = key(KeyCode::Character('w'), false, false);

    assert!(navigation.handle_key_event(&down, KeyboardAuthorityMode::Capture));
    assert_eq!(navigation.held_key_count(), 1);
    let before_repeat = navigation.state();
    for _ in 0..30 {
        assert!(navigation.handle_key_event(&repeat, KeyboardAuthorityMode::Capture));
    }
    assert_eq!(navigation.state(), before_repeat);
    assert_eq!(navigation.held_key_count(), 1);

    assert!(navigation.advance(0.05).unwrap());
    assert!(navigation.handle_key_event(&up, KeyboardAuthorityMode::Capture));
    assert!(!navigation.needs_update());
    let stopped = navigation.state();
    assert!(!navigation.advance(0.05).unwrap());
    assert_eq!(navigation.state(), stopped);
}

#[test]
fn three_d_navigation_capture_cancel_clears_held_keys_and_pointer_gesture() {
    let mut navigation = controller(CameraNavigationMode3::Fly);
    assert!(navigation.handle_key_event(
        &key(KeyCode::Character('d'), true, false),
        KeyboardAuthorityMode::Capture,
    ));
    navigation
        .begin_pointer_gesture(CameraPointerGesture3::RotateOrLook, (20.0, 20.0))
        .unwrap();
    assert!(
        !navigation
            .begin_pointer_gesture(CameraPointerGesture3::Pan, (21.0, 21.0))
            .unwrap()
    );
    assert_eq!(
        navigation.active_pointer_gesture(),
        Some(CameraPointerGesture3::RotateOrLook)
    );
    assert!(navigation.needs_update());
    assert!(navigation.active_pointer_gesture().is_some());

    assert!(navigation.cancel_input());
    assert!(!navigation.needs_update());
    assert_eq!(navigation.held_key_count(), 0);
    assert_eq!(navigation.active_pointer_gesture(), None);
    let stopped = navigation.state();
    assert!(!navigation.advance(0.05).unwrap());
    assert_eq!(navigation.state(), stopped);
}

#[test]
fn three_d_navigation_mode_switch_preserves_pose_and_clears_transient_input() {
    let mut navigation = controller(CameraNavigationMode3::Orbit);
    navigation
        .begin_pointer_gesture(CameraPointerGesture3::RotateOrLook, (10.0, 10.0))
        .unwrap();
    navigation.pointer_moved((30.0, 22.0)).unwrap();
    navigation.end_pointer_gesture();
    let orbit_pose = navigation.state().pose();
    let projection = navigation.state().projection();

    assert!(navigation.set_mode(CameraNavigationMode3::Fly));
    assert_eq!(navigation.state().pose(), orbit_pose);
    assert_eq!(navigation.state().projection(), projection);
    assert!(navigation.handle_key_event(
        &key(KeyCode::Character('w'), true, false),
        KeyboardAuthorityMode::Capture,
    ));
    assert!(navigation.needs_update());

    let fly_pose = navigation.state().pose();
    assert!(navigation.set_mode(CameraNavigationMode3::Orbit));
    assert_eq!(navigation.state().pose(), fly_pose);
    assert_eq!(navigation.state().projection(), projection);
    assert!(!navigation.needs_update());
    assert_eq!(navigation.held_key_count(), 0);
}

#[test]
fn three_d_navigation_mode_unbound_keys_and_orbit_mode_do_not_leak() {
    let mut navigation = controller(CameraNavigationMode3::Fly);
    let initial = navigation.state();
    assert!(!navigation.handle_key_event(
        &key(KeyCode::Character('w'), true, false),
        KeyboardAuthorityMode::Navigation,
    ));
    assert!(!navigation.handle_key_event(
        &key(KeyCode::Character('x'), true, false),
        KeyboardAuthorityMode::Capture,
    ));
    assert_eq!(navigation.state(), initial);
    assert!(!navigation.needs_update());

    navigation.set_mode(CameraNavigationMode3::Orbit);
    assert!(!navigation.handle_key_event(
        &key(KeyCode::Character('w'), true, false),
        KeyboardAuthorityMode::Capture,
    ));
    assert!(!navigation.needs_update());
    assert_eq!(navigation.state(), initial);
}

#[test]
fn three_d_navigation_fly_diagonal_speed_is_normalized_and_modifier_is_bounded() {
    let mut forward = controller(CameraNavigationMode3::Fly);
    let mut diagonal = forward.clone();
    let mut boosted = forward.clone();
    let mut opposed = forward.clone();
    let start = forward.state().position();

    forward.handle_key_event(
        &key(KeyCode::Character('w'), true, false),
        KeyboardAuthorityMode::Capture,
    );
    diagonal.handle_key_event(
        &key(KeyCode::Character('w'), true, false),
        KeyboardAuthorityMode::Capture,
    );
    diagonal.handle_key_event(
        &key(KeyCode::Character('d'), true, false),
        KeyboardAuthorityMode::Capture,
    );
    boosted.handle_key_event(
        &key(KeyCode::Character('w'), true, false),
        KeyboardAuthorityMode::Capture,
    );
    boosted.handle_key_event(
        &key(KeyCode::Shift, true, false),
        KeyboardAuthorityMode::Capture,
    );
    opposed.handle_key_event(
        &key(KeyCode::Character('w'), true, false),
        KeyboardAuthorityMode::Capture,
    );
    opposed.handle_key_event(
        &key(KeyCode::Character('s'), true, false),
        KeyboardAuthorityMode::Capture,
    );
    assert!(!opposed.needs_update());
    assert!(!opposed.advance(0.1).unwrap());
    opposed.handle_key_event(
        &key(KeyCode::Character('s'), false, false),
        KeyboardAuthorityMode::Capture,
    );
    assert!(opposed.needs_update());

    forward.advance(0.1).unwrap();
    diagonal.advance(0.1).unwrap();
    boosted.advance(0.1).unwrap();
    let normal_distance = distance(start, forward.state().position());
    let diagonal_distance = distance(start, diagonal.state().position());
    let boosted_distance = distance(start, boosted.state().position());
    assert!((diagonal_distance - normal_distance).abs() < 0.000_001);
    assert!((boosted_distance / normal_distance - 4.0).abs() < 0.000_001);
}

#[test]
fn three_d_navigation_invalid_pointer_and_frame_inputs_are_transactional() {
    let mut navigation = controller(CameraNavigationMode3::Fly);
    let initial = navigation.state();
    assert!(
        navigation
            .begin_pointer_gesture(CameraPointerGesture3::RotateOrLook, (f32::NAN, 0.0))
            .is_err()
    );
    assert_eq!(navigation.active_pointer_gesture(), None);
    assert!(navigation.advance(f32::NAN).is_err());
    assert!(navigation.scroll(f32::INFINITY).is_err());
    assert_eq!(navigation.state(), initial);

    let mut invalid_policy = CameraNavigationPolicyDescriptor3::default();
    invalid_policy.fly_units_per_second = f64::NAN;
    assert!(CameraNavigationPolicy3::try_new(invalid_policy).is_err());
    assert!(
        FlyKeyBindings3::try_new(
            KeyCode::Character('w'),
            KeyCode::Character('w'),
            KeyCode::Character('a'),
            KeyCode::Character('d'),
            KeyCode::Character('e'),
            KeyCode::Character('q'),
            KeyCode::Shift,
        )
        .is_err()
    );
    assert!(CameraState3::try_orbit(WorldPoint3::origin(), 0.0, 0.0, 0.0, perspective(),).is_err());

    let mut bounded = controller(CameraNavigationMode3::Fly);
    let start = bounded.state().position();
    bounded.handle_key_event(
        &key(KeyCode::Character('w'), true, false),
        KeyboardAuthorityMode::Capture,
    );
    assert!(bounded.advance(10.0).unwrap());
    assert!((distance(start, bounded.state().position()) - 0.25).abs() < 0.000_001);
}

#[test]
fn three_d_navigation_showcase_uses_existing_capture_and_frame_authority() {
    let viewport = include_str!("../examples/showcase/tab_viewport_3d.rs");
    let screen = include_str!("../examples/showcase/main.rs");
    for required in [
        "cx.request_keyboard_capture()",
        "cx.capture_pointer(button)",
        "cx.keyboard_mode",
        "cx.request_continuous_frames()",
        "self.navigation.advance(dt)",
        "fn on_capture_leave",
        "fn on_blur",
        "self.navigation.cancel_input()",
        "cx.release_pointer()",
        "self.model.clone()",
    ] {
        assert!(
            viewport.contains(required),
            "Showcase camera vertical is missing {required}"
        );
    }
    assert!(viewport.contains("CameraNavigationMode3::Orbit"));
    assert!(viewport.contains("CameraNavigationMode3::Fly"));
    assert!(screen.contains("viewport_3d_fly: false"));
}
