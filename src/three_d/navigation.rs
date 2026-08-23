//! Checked, renderer-independent camera presentation and interaction policy.
//!
//! The consuming widget retains framework focus, capture, invalidation, and
//! scheduling authority. This module only transforms canonical input and
//! engine-supplied frame deltas into immutable camera view descriptions.

use glam::{DVec3, Quat, Vec3};
use thiserror::Error;

use crate::core::event::{KeyCode, KeyEvent, KeyboardAuthorityMode};

use super::math::{
    Math3DError, Orientation3, OrthographicProjection, Projection3, RigidPose3, ViewDescriptor3,
    WorldPoint3,
};

const MAX_ABSOLUTE_PITCH: f32 = std::f32::consts::FRAC_PI_2 - 0.0001;

/// Rejection from checked camera state, policy, or input integration.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum CameraNavigationError {
    #[error("camera yaw must be finite")]
    InvalidYaw,
    #[error("camera pitch must be finite and remain inside the open vertical poles")]
    InvalidPitch,
    #[error("orbit distance must be finite and strictly positive")]
    InvalidOrbitDistance,
    #[error("camera navigation policy contains an invalid finite bound")]
    InvalidPolicy,
    #[error("fly key bindings must be pairwise distinct")]
    DuplicateFlyKeyBinding,
    #[error("pointer position or delta must be finite")]
    InvalidPointerInput,
    #[error("frame delta must be finite and non-negative")]
    InvalidFrameDelta,
    #[error(transparent)]
    Math(#[from] Math3DError),
}

/// Active camera interaction policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraNavigationMode3 {
    Orbit,
    Fly,
}

/// One pointer-captured camera gesture owned by the consuming widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraPointerGesture3 {
    RotateOrLook,
    Pan,
}

/// Configurable logical key bindings for held Fly motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlyKeyBindings3 {
    forward: KeyCode,
    back: KeyCode,
    left: KeyCode,
    right: KeyCode,
    up: KeyCode,
    down: KeyCode,
    speed_modifier: KeyCode,
}

impl FlyKeyBindings3 {
    pub fn try_new(
        forward: KeyCode,
        back: KeyCode,
        left: KeyCode,
        right: KeyCode,
        up: KeyCode,
        down: KeyCode,
        speed_modifier: KeyCode,
    ) -> Result<Self, CameraNavigationError> {
        let bindings = [forward, back, left, right, up, down, speed_modifier];
        for (index, binding) in bindings.iter().enumerate() {
            if bindings[index + 1..].contains(binding) {
                return Err(CameraNavigationError::DuplicateFlyKeyBinding);
            }
        }
        Ok(Self {
            forward,
            back,
            left,
            right,
            up,
            down,
            speed_modifier,
        })
    }

    pub const fn forward(self) -> KeyCode {
        self.forward
    }

    pub const fn back(self) -> KeyCode {
        self.back
    }

    pub const fn left(self) -> KeyCode {
        self.left
    }

    pub const fn right(self) -> KeyCode {
        self.right
    }

    pub const fn up(self) -> KeyCode {
        self.up
    }

    pub const fn down(self) -> KeyCode {
        self.down
    }

    pub const fn speed_modifier(self) -> KeyCode {
        self.speed_modifier
    }
}

impl Default for FlyKeyBindings3 {
    fn default() -> Self {
        Self {
            forward: KeyCode::Character('w'),
            back: KeyCode::Character('s'),
            left: KeyCode::Character('a'),
            right: KeyCode::Character('d'),
            up: KeyCode::Character('e'),
            down: KeyCode::Character('q'),
            speed_modifier: KeyCode::Shift,
        }
    }
}

/// Unchecked camera navigation policy input.
///
/// Pass this descriptor through [`CameraNavigationPolicy3::try_new`] before use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraNavigationPolicyDescriptor3 {
    pub fly_keys: FlyKeyBindings3,
    pub look_radians_per_pixel: f32,
    pub pan_units_per_pixel_at_unit_distance: f64,
    pub fly_units_per_second: f64,
    pub speed_modifier_multiplier: f64,
    pub zoom_exponent_per_unit: f64,
    pub pitch_limit_radians: f32,
    pub minimum_orbit_distance: f64,
    pub maximum_orbit_distance: f64,
    pub minimum_orthographic_span: f32,
    pub maximum_orthographic_span: f32,
    pub maximum_pointer_delta: f32,
    pub maximum_scroll_delta: f32,
    pub maximum_frame_delta: f32,
}

impl Default for CameraNavigationPolicyDescriptor3 {
    fn default() -> Self {
        Self {
            fly_keys: FlyKeyBindings3::default(),
            look_radians_per_pixel: 0.008,
            pan_units_per_pixel_at_unit_distance: 0.002,
            fly_units_per_second: 2.5,
            speed_modifier_multiplier: 4.0,
            zoom_exponent_per_unit: 0.14,
            pitch_limit_radians: 89.0_f32.to_radians(),
            minimum_orbit_distance: 0.05,
            maximum_orbit_distance: 1_000_000.0,
            minimum_orthographic_span: 0.01,
            maximum_orthographic_span: 1_000_000.0,
            maximum_pointer_delta: 4096.0,
            maximum_scroll_delta: 16.0,
            maximum_frame_delta: 0.1,
        }
    }
}

/// Finite, internally consistent camera navigation policy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraNavigationPolicy3 {
    descriptor: CameraNavigationPolicyDescriptor3,
}

impl CameraNavigationPolicy3 {
    pub fn try_new(
        descriptor: CameraNavigationPolicyDescriptor3,
    ) -> Result<Self, CameraNavigationError> {
        let finite_positive_f32 = |value: f32| value.is_finite() && value > 0.0;
        let finite_positive_f64 = |value: f64| value.is_finite() && value > 0.0;
        if !finite_positive_f32(descriptor.look_radians_per_pixel)
            || !finite_positive_f64(descriptor.pan_units_per_pixel_at_unit_distance)
            || !finite_positive_f64(descriptor.fly_units_per_second)
            || !descriptor.speed_modifier_multiplier.is_finite()
            || descriptor.speed_modifier_multiplier < 1.0
            || !finite_positive_f64(descriptor.zoom_exponent_per_unit)
            || !finite_positive_f32(descriptor.pitch_limit_radians)
            || descriptor.pitch_limit_radians > MAX_ABSOLUTE_PITCH
            || !finite_positive_f64(descriptor.minimum_orbit_distance)
            || !finite_positive_f64(descriptor.maximum_orbit_distance)
            || descriptor.maximum_orbit_distance < descriptor.minimum_orbit_distance
            || !finite_positive_f32(descriptor.minimum_orthographic_span)
            || !finite_positive_f32(descriptor.maximum_orthographic_span)
            || descriptor.maximum_orthographic_span < descriptor.minimum_orthographic_span
            || !finite_positive_f32(descriptor.maximum_pointer_delta)
            || !finite_positive_f32(descriptor.maximum_scroll_delta)
            || !finite_positive_f32(descriptor.maximum_frame_delta)
        {
            return Err(CameraNavigationError::InvalidPolicy);
        }

        FlyKeyBindings3::try_new(
            descriptor.fly_keys.forward(),
            descriptor.fly_keys.back(),
            descriptor.fly_keys.left(),
            descriptor.fly_keys.right(),
            descriptor.fly_keys.up(),
            descriptor.fly_keys.down(),
            descriptor.fly_keys.speed_modifier(),
        )?;

        Ok(Self { descriptor })
    }

    pub const fn descriptor(self) -> CameraNavigationPolicyDescriptor3 {
        self.descriptor
    }

    pub const fn fly_keys(self) -> FlyKeyBindings3 {
        self.descriptor.fly_keys
    }
}

impl Default for CameraNavigationPolicy3 {
    fn default() -> Self {
        Self::try_new(CameraNavigationPolicyDescriptor3::default())
            .expect("default camera navigation policy is valid")
    }
}

/// Checked camera presentation state shared by Orbit and Fly policies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraState3 {
    position: WorldPoint3,
    orientation: Orientation3,
    yaw: f32,
    pitch: f32,
    orbit_target: WorldPoint3,
    orbit_distance: f64,
    projection: Projection3,
}

impl CameraState3 {
    pub fn try_orbit(
        orbit_target: WorldPoint3,
        yaw: f32,
        pitch: f32,
        orbit_distance: f64,
        projection: Projection3,
    ) -> Result<Self, CameraNavigationError> {
        validate_angles(yaw, pitch)?;
        validate_orbit_distance(orbit_distance)?;
        let yaw = normalize_yaw(yaw);
        let orientation = orientation_from_angles(yaw, pitch)?;
        let forward = forward_axis(orientation);
        let position = translate_point(orbit_target, -forward * orbit_distance)?;
        Ok(Self {
            position,
            orientation,
            yaw,
            pitch,
            orbit_target,
            orbit_distance,
            projection,
        })
    }

    pub fn try_fly(
        position: WorldPoint3,
        yaw: f32,
        pitch: f32,
        orbit_distance: f64,
        projection: Projection3,
    ) -> Result<Self, CameraNavigationError> {
        validate_angles(yaw, pitch)?;
        validate_orbit_distance(orbit_distance)?;
        let yaw = normalize_yaw(yaw);
        let orientation = orientation_from_angles(yaw, pitch)?;
        let orbit_target = translate_point(position, forward_axis(orientation) * orbit_distance)?;
        Ok(Self {
            position,
            orientation,
            yaw,
            pitch,
            orbit_target,
            orbit_distance,
            projection,
        })
    }

    pub const fn position(self) -> WorldPoint3 {
        self.position
    }

    pub const fn orientation(self) -> Orientation3 {
        self.orientation
    }

    pub const fn yaw(self) -> f32 {
        self.yaw
    }

    pub const fn pitch(self) -> f32 {
        self.pitch
    }

    pub const fn orbit_target(self) -> WorldPoint3 {
        self.orbit_target
    }

    pub const fn orbit_distance(self) -> f64 {
        self.orbit_distance
    }

    pub const fn projection(self) -> Projection3 {
        self.projection
    }

    pub const fn pose(self) -> RigidPose3 {
        RigidPose3::new(self.position, self.orientation)
    }

    pub const fn view_descriptor(self) -> ViewDescriptor3 {
        ViewDescriptor3::new(self.pose(), self.projection)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct HeldFlyKeys {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    speed_modifier: bool,
}

impl HeldFlyKeys {
    fn movement_active(self) -> bool {
        self.forward != self.back || self.left != self.right || self.up != self.down
    }

    fn count(self) -> u8 {
        [
            self.forward,
            self.back,
            self.left,
            self.right,
            self.up,
            self.down,
            self.speed_modifier,
        ]
        .into_iter()
        .filter(|held| *held)
        .count() as u8
    }

    fn update(&mut self, key_code: KeyCode, is_down: bool, bindings: FlyKeyBindings3) -> bool {
        let slot = if key_code == bindings.forward() {
            &mut self.forward
        } else if key_code == bindings.back() {
            &mut self.back
        } else if key_code == bindings.left() {
            &mut self.left
        } else if key_code == bindings.right() {
            &mut self.right
        } else if key_code == bindings.up() {
            &mut self.up
        } else if key_code == bindings.down() {
            &mut self.down
        } else if key_code == bindings.speed_modifier() {
            &mut self.speed_modifier
        } else {
            return false;
        };
        *slot = is_down;
        true
    }

    fn matches(key_code: KeyCode, bindings: FlyKeyBindings3) -> bool {
        key_code == bindings.forward()
            || key_code == bindings.back()
            || key_code == bindings.left()
            || key_code == bindings.right()
            || key_code == bindings.up()
            || key_code == bindings.down()
            || key_code == bindings.speed_modifier()
    }
}

/// Optional retained camera controller with no framework or rendering ownership.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraNavigationController3 {
    state: CameraState3,
    policy: CameraNavigationPolicy3,
    mode: CameraNavigationMode3,
    held: HeldFlyKeys,
    active_gesture: Option<CameraPointerGesture3>,
    last_pointer: Option<(f32, f32)>,
}

impl CameraNavigationController3 {
    pub fn try_new(
        state: CameraState3,
        policy: CameraNavigationPolicy3,
        mode: CameraNavigationMode3,
    ) -> Result<Self, CameraNavigationError> {
        if state.pitch.abs() > policy.descriptor.pitch_limit_radians
            || state.orbit_distance < policy.descriptor.minimum_orbit_distance
            || state.orbit_distance > policy.descriptor.maximum_orbit_distance
        {
            return Err(CameraNavigationError::InvalidPolicy);
        }
        if let Projection3::Orthographic(projection) = state.projection {
            if projection.vertical_span() < policy.descriptor.minimum_orthographic_span
                || projection.vertical_span() > policy.descriptor.maximum_orthographic_span
            {
                return Err(CameraNavigationError::InvalidPolicy);
            }
        }
        Ok(Self {
            state,
            policy,
            mode,
            held: HeldFlyKeys::default(),
            active_gesture: None,
            last_pointer: None,
        })
    }

    pub const fn state(&self) -> CameraState3 {
        self.state
    }

    pub const fn policy(&self) -> CameraNavigationPolicy3 {
        self.policy
    }

    pub const fn mode(&self) -> CameraNavigationMode3 {
        self.mode
    }

    pub const fn view_descriptor(&self) -> ViewDescriptor3 {
        self.state.view_descriptor()
    }

    /// Changes interaction policy without changing camera pose or projection.
    pub fn set_mode(&mut self, mode: CameraNavigationMode3) -> bool {
        if self.mode == mode {
            return false;
        }
        self.cancel_input();
        self.mode = mode;
        true
    }

    pub fn set_projection(
        &mut self,
        projection: Projection3,
    ) -> Result<bool, CameraNavigationError> {
        if self.state.projection == projection {
            return Ok(false);
        }
        if let Projection3::Orthographic(orthographic) = projection {
            if orthographic.vertical_span() < self.policy.descriptor.minimum_orthographic_span
                || orthographic.vertical_span() > self.policy.descriptor.maximum_orthographic_span
            {
                return Err(CameraNavigationError::InvalidPolicy);
            }
        }
        self.state.projection = projection;
        Ok(true)
    }

    pub fn reset(&mut self, state: CameraState3) -> Result<bool, CameraNavigationError> {
        Self::try_new(state, self.policy, self.mode)?;
        let changed = self.state != state
            || self.held != HeldFlyKeys::default()
            || self.active_gesture.is_some();
        self.cancel_input();
        self.state = state;
        Ok(changed)
    }

    /// Begins one pointer gesture from a finite widget-local position.
    ///
    /// Returns `false` when another gesture is already active.
    pub fn begin_pointer_gesture(
        &mut self,
        gesture: CameraPointerGesture3,
        local_position: (f32, f32),
    ) -> Result<bool, CameraNavigationError> {
        validate_pointer_position(local_position)?;
        if self.active_gesture.is_some() {
            return Ok(false);
        }
        self.active_gesture = Some(gesture);
        self.last_pointer = Some(local_position);
        Ok(true)
    }

    pub fn pointer_moved(
        &mut self,
        local_position: (f32, f32),
    ) -> Result<bool, CameraNavigationError> {
        validate_pointer_position(local_position)?;
        let (Some(gesture), Some(previous)) = (self.active_gesture, self.last_pointer) else {
            return Ok(false);
        };
        let delta_x = local_position.0 - previous.0;
        let delta_y = local_position.1 - previous.1;
        if !(delta_x.is_finite() && delta_y.is_finite()) {
            return Err(CameraNavigationError::InvalidPointerInput);
        }
        let limit = self.policy.descriptor.maximum_pointer_delta;
        let delta_x = delta_x.clamp(-limit, limit);
        let delta_y = delta_y.clamp(-limit, limit);
        let changed = match gesture {
            CameraPointerGesture3::RotateOrLook => self.rotate_or_look(delta_x, delta_y)?,
            CameraPointerGesture3::Pan => self.pan(delta_x, delta_y)?,
        };
        self.last_pointer = Some(local_position);
        Ok(changed)
    }

    pub fn end_pointer_gesture(&mut self) -> bool {
        let was_active = self.active_gesture.is_some();
        self.active_gesture = None;
        self.last_pointer = None;
        was_active
    }

    pub const fn active_pointer_gesture(&self) -> Option<CameraPointerGesture3> {
        self.active_gesture
    }

    /// Applies a routed key transition only under explicit keyboard capture.
    ///
    /// Repeat events are consumed for bound keys but never change held state.
    pub fn handle_key_event(&mut self, event: &KeyEvent, authority: KeyboardAuthorityMode) -> bool {
        if authority != KeyboardAuthorityMode::Capture || self.mode != CameraNavigationMode3::Fly {
            return false;
        }
        let bindings = self.policy.fly_keys();
        if !HeldFlyKeys::matches(event.key_code, bindings) {
            return false;
        }
        if !event.is_repeat {
            self.held.update(event.key_code, event.is_down, bindings);
        }
        true
    }

    /// Clears all held keys and active pointer gesture state.
    pub fn cancel_input(&mut self) -> bool {
        let changed = self.held != HeldFlyKeys::default() || self.active_gesture.is_some();
        self.held = HeldFlyKeys::default();
        self.active_gesture = None;
        self.last_pointer = None;
        changed
    }

    pub fn needs_update(&self) -> bool {
        self.mode == CameraNavigationMode3::Fly && self.held.movement_active()
    }

    pub fn held_key_count(&self) -> u8 {
        self.held.count()
    }

    /// Integrates held Fly motion from the engine-supplied frame delta.
    pub fn advance(&mut self, frame_delta: f32) -> Result<bool, CameraNavigationError> {
        if !frame_delta.is_finite() || frame_delta < 0.0 {
            return Err(CameraNavigationError::InvalidFrameDelta);
        }
        if frame_delta == 0.0 || !self.needs_update() {
            return Ok(false);
        }

        let forward_amount = bool_axis(self.held.forward, self.held.back);
        let right_amount = bool_axis(self.held.right, self.held.left);
        let vertical_amount = bool_axis(self.held.up, self.held.down);
        let mut direction = forward_axis(self.state.orientation) * forward_amount
            + right_axis(self.state.orientation) * right_amount
            + DVec3::Y * vertical_amount;
        let length = direction.length();
        if length == 0.0 {
            return Ok(false);
        }
        direction /= length;

        let descriptor = self.policy.descriptor;
        let speed_multiplier = if self.held.speed_modifier {
            descriptor.speed_modifier_multiplier
        } else {
            1.0
        };
        let admitted_delta = frame_delta.min(descriptor.maximum_frame_delta) as f64;
        let translation =
            direction * descriptor.fly_units_per_second * speed_multiplier * admitted_delta;
        self.translate_camera_and_target(translation)?;
        Ok(true)
    }

    /// Applies perspective dolly or orthographic zoom from routed wheel input.
    pub fn scroll(&mut self, delta_y: f32) -> Result<bool, CameraNavigationError> {
        if !delta_y.is_finite() {
            return Err(CameraNavigationError::InvalidPointerInput);
        }
        if delta_y == 0.0 {
            return Ok(false);
        }
        let descriptor = self.policy.descriptor;
        let delta = delta_y.clamp(
            -descriptor.maximum_scroll_delta,
            descriptor.maximum_scroll_delta,
        ) as f64;
        let scale = (-delta * descriptor.zoom_exponent_per_unit).exp();

        match self.state.projection {
            Projection3::Orthographic(projection) => {
                let span = (projection.vertical_span() as f64 * scale).clamp(
                    descriptor.minimum_orthographic_span as f64,
                    descriptor.maximum_orthographic_span as f64,
                ) as f32;
                if span == projection.vertical_span() {
                    return Ok(false);
                }
                self.state.projection =
                    OrthographicProjection::try_new(span, projection.near(), projection.far())?
                        .into();
                Ok(true)
            }
            Projection3::Perspective(_) if self.mode == CameraNavigationMode3::Orbit => {
                let distance = (self.state.orbit_distance * scale).clamp(
                    descriptor.minimum_orbit_distance,
                    descriptor.maximum_orbit_distance,
                );
                if distance == self.state.orbit_distance {
                    return Ok(false);
                }
                let position = translate_point(
                    self.state.orbit_target,
                    -forward_axis(self.state.orientation) * distance,
                )?;
                self.state.position = position;
                self.state.orbit_distance = distance;
                Ok(true)
            }
            Projection3::Perspective(_) => {
                let translation = forward_axis(self.state.orientation)
                    * self.state.orbit_distance
                    * (1.0 - scale);
                self.translate_camera_and_target(translation)?;
                Ok(true)
            }
        }
    }

    fn rotate_or_look(
        &mut self,
        delta_x: f32,
        delta_y: f32,
    ) -> Result<bool, CameraNavigationError> {
        if delta_x == 0.0 && delta_y == 0.0 {
            return Ok(false);
        }
        let descriptor = self.policy.descriptor;
        let yaw = normalize_yaw(self.state.yaw - delta_x * descriptor.look_radians_per_pixel);
        let pitch = (self.state.pitch + delta_y * descriptor.look_radians_per_pixel).clamp(
            -descriptor.pitch_limit_radians,
            descriptor.pitch_limit_radians,
        );
        if yaw == self.state.yaw && pitch == self.state.pitch {
            return Ok(false);
        }
        let orientation = orientation_from_angles(yaw, pitch)?;
        let forward = forward_axis(orientation);
        let (position, orbit_target) = match self.mode {
            CameraNavigationMode3::Orbit => (
                translate_point(
                    self.state.orbit_target,
                    -forward * self.state.orbit_distance,
                )?,
                self.state.orbit_target,
            ),
            CameraNavigationMode3::Fly => (
                self.state.position,
                translate_point(self.state.position, forward * self.state.orbit_distance)?,
            ),
        };
        self.state.position = position;
        self.state.orientation = orientation;
        self.state.yaw = yaw;
        self.state.pitch = pitch;
        self.state.orbit_target = orbit_target;
        Ok(true)
    }

    fn pan(&mut self, delta_x: f32, delta_y: f32) -> Result<bool, CameraNavigationError> {
        if delta_x == 0.0 && delta_y == 0.0 {
            return Ok(false);
        }
        let scale =
            self.policy.descriptor.pan_units_per_pixel_at_unit_distance * self.state.orbit_distance;
        let translation = -right_axis(self.state.orientation) * delta_x as f64 * scale
            + up_axis(self.state.orientation) * delta_y as f64 * scale;
        self.translate_camera_and_target(translation)?;
        Ok(true)
    }

    fn translate_camera_and_target(
        &mut self,
        translation: DVec3,
    ) -> Result<(), CameraNavigationError> {
        let position = translate_point(self.state.position, translation)?;
        let orbit_target = translate_point(self.state.orbit_target, translation)?;
        self.state.position = position;
        self.state.orbit_target = orbit_target;
        Ok(())
    }
}

fn validate_angles(yaw: f32, pitch: f32) -> Result<(), CameraNavigationError> {
    if !yaw.is_finite() {
        return Err(CameraNavigationError::InvalidYaw);
    }
    if !pitch.is_finite() || pitch.abs() > MAX_ABSOLUTE_PITCH {
        return Err(CameraNavigationError::InvalidPitch);
    }
    Ok(())
}

fn validate_orbit_distance(distance: f64) -> Result<(), CameraNavigationError> {
    if !distance.is_finite() || distance <= 0.0 {
        return Err(CameraNavigationError::InvalidOrbitDistance);
    }
    Ok(())
}

fn validate_pointer_position(position: (f32, f32)) -> Result<(), CameraNavigationError> {
    if position.0.is_finite() && position.1.is_finite() {
        Ok(())
    } else {
        Err(CameraNavigationError::InvalidPointerInput)
    }
}

fn normalize_yaw(yaw: f32) -> f32 {
    (yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn orientation_from_angles(yaw: f32, pitch: f32) -> Result<Orientation3, CameraNavigationError> {
    validate_angles(yaw, pitch)?;
    let orientation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch);
    Ok(Orientation3::try_from_xyzw(
        orientation.x,
        orientation.y,
        orientation.z,
        orientation.w,
    )?)
}

fn orientation_quat(orientation: Orientation3) -> Quat {
    Quat::from_xyzw(
        orientation.x(),
        orientation.y(),
        orientation.z(),
        orientation.w(),
    )
}

fn forward_axis(orientation: Orientation3) -> DVec3 {
    (orientation_quat(orientation) * Vec3::NEG_Z).as_dvec3()
}

fn right_axis(orientation: Orientation3) -> DVec3 {
    (orientation_quat(orientation) * Vec3::X).as_dvec3()
}

fn up_axis(orientation: Orientation3) -> DVec3 {
    (orientation_quat(orientation) * Vec3::Y).as_dvec3()
}

fn bool_axis(positive: bool, negative: bool) -> f64 {
    f64::from(u8::from(positive)) - f64::from(u8::from(negative))
}

fn translate_point(
    point: WorldPoint3,
    translation: DVec3,
) -> Result<WorldPoint3, CameraNavigationError> {
    if !translation.is_finite() {
        return Err(CameraNavigationError::Math(Math3DError::ArithmeticOverflow));
    }
    Ok(WorldPoint3::try_new(
        point.x() + translation.x,
        point.y() + translation.y,
        point.z() + translation.z,
    )?)
}
