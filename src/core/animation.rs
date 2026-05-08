// ============================================================================
// SPEC-HAL-021: Animation Engine Skeleton
// ============================================================================
//
// Core animation runtime for time-driven value interpolation.
//
// BINDING INVARIANTS (Constitution-grade):
//
// ANIM-INV-1: Non-Ownership of Authoritative State
//   Animation MUST NOT own or mutate authoritative engine state.
//
// ANIM-INV-2: No Gesture / No Physics
//   Animation MUST NOT implement inertia, momentum, velocity, friction, decay.
//
// ANIM-INV-3: Single Time Authority
//   Animation MUST use only the engine's monotonic time source.
//
// ANIM-INV-4: Phase-Safe Snapshot Consumption
//   Timeline update occurs pre-layout. After layout begins, animation state is read-only.
//
// ANIM-INV-5: Identity Through IDs, Not References
//   Animation handles MUST be ID-based, not references.
//
// ANIM-INV-6: No Structural Effects
//   Animations MUST NOT cause structural changes (insert/remove/reparent).
//
// ANIM-INV-7: Determinism
//   Given identical inputs, output MUST be identical. No frame-rate dependence.
//
// ANIM-INV-8: Opt-In Only
//   No implicit or global animation is permitted.
//
// ANIM-INV-9: Allocation Discipline
//   Per-frame timeline update MUST NOT allocate.
// ============================================================================

use std::any::{Any, TypeId};

#[cfg(debug_assertions)]
use std::cell::Cell;

use crate::core::math::Point;
use crate::core::paint::Color;

// ============================================================================
// Debug Phase Tracking (ANIM-INV-4)
// ============================================================================

#[cfg(debug_assertions)]
thread_local! {
    /// True after layout begins, false after timeline.update() completes.
    /// Used to enforce ANIM-INV-4: no timeline mutation after layout begins.
    static LAYOUT_PHASE_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

/// DEBUG: Mark layout phase as started. Called at start of layout_tree().
#[cfg(debug_assertions)]
pub fn debug_mark_layout_started() {
    LAYOUT_PHASE_ACTIVE.with(|f| f.set(true));
}

/// DEBUG: Mark layout phase as ended. Called after paint_tree().
#[cfg(debug_assertions)]
pub fn debug_mark_layout_ended() {
    LAYOUT_PHASE_ACTIVE.with(|f| f.set(false));
}

/// DEBUG: Check if layout phase is active.
#[cfg(debug_assertions)]
fn is_layout_phase_active() -> bool {
    LAYOUT_PHASE_ACTIVE.with(|f| f.get())
}

// ============================================================================
// Core Types
// ============================================================================

/// Unique identifier for an animation instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AnimationId(pub u64);

/// Handle to a running animation.
///
/// Widgets store these in their internal state to track active animations.
/// The handle is ID-based (ANIM-INV-5) and does not store references.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TransitionHandle {
    pub id: AnimationId,
}

impl TransitionHandle {
    pub fn new(id: AnimationId) -> Self {
        Self { id }
    }
}

/// Easing function for animation interpolation.
///
/// Easing transforms the linear progress `t` (0..1) into a curved value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Easing {
    /// Linear interpolation (no easing).
    Linear,
    /// Ease in (slow start, fast end).
    EaseIn,
    /// Ease out (fast start, slow end).
    EaseOut,
    /// Ease in-out (slow start and end).
    EaseInOut,
    /// Cubic bezier curve with control points.
    CubicBezier { p1: (f32, f32), p2: (f32, f32) },
}

impl Easing {
    /// Apply easing function to linear progress t (0..1).
    /// Returns eased progress (0..1).
    #[inline]
    pub fn apply(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::EaseIn => t * t,
            Easing::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            Easing::EaseInOut => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
                }
            }
            Easing::CubicBezier { p1, p2 } => cubic_bezier_y(t, p1.0, p1.1, p2.0, p2.1),
        }
    }
}

/// Evaluate cubic bezier Y value for a given T parameter.
/// Control points: (0,0), (x1,y1), (x2,y2), (1,1)
/// This is a simplified evaluation - for production, use iterative solve for x→t mapping.
#[inline]
fn cubic_bezier_y(t: f32, _x1: f32, y1: f32, _x2: f32, y2: f32) -> f32 {
    // For now, use direct t→y mapping (assumes x≈t, which is approximate).
    // A proper implementation would solve for t given x, then evaluate y(t).
    // This is acceptable for common UI curves where x1≈0.4, x2≈0.6.
    let t2 = t * t;
    let t3 = t2 * t;
    let mt = 1.0 - t;
    let mt2 = mt * mt;
    let _mt3 = mt2 * mt;

    // Bezier: (1-t)³*0 + 3*(1-t)²*t*y1 + 3*(1-t)*t²*y2 + t³*1
    3.0 * mt2 * t * y1 + 3.0 * mt * t2 * y2 + t3
}

// ============================================================================
// Interpolatable Trait
// ============================================================================

/// Trait for types that can be interpolated between two values.
///
/// SPEC-HAL-021 §5.3: Required implementations for f32, f64, Point (Vec2), Color.
pub trait Interpolatable: Clone + Send + 'static {
    /// Linear interpolation from `a` to `b` at progress `t` (0..1).
    fn lerp(a: &Self, b: &Self, t: f32) -> Self;
}

impl Interpolatable for f32 {
    #[inline]
    fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        a + (b - a) * t
    }
}

impl Interpolatable for f64 {
    #[inline]
    fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        a + (b - a) * (t as f64)
    }
}

impl Interpolatable for Point {
    #[inline]
    fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
    }
}

impl Interpolatable for Color {
    #[inline]
    fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        // Linear interpolation in linear color space
        Color::from_linear(
            a.r + (b.r - a.r) * t,
            a.g + (b.g - a.g) * t,
            a.b + (b.b - a.b) * t,
            a.a + (b.a - a.a) * t,
        )
    }
}

// ============================================================================
// Animation Definition
// ============================================================================

/// Animation definition: interpolates from `from` to `to` over `duration` using `easing`.
///
/// This is the input to `Timeline::start()`. The Timeline stores an internal
/// representation (ActiveAnimation) that tracks runtime state.
#[derive(Debug, Clone)]
pub struct Animation<T: Interpolatable> {
    /// Starting value
    pub from: T,
    /// Ending value
    pub to: T,
    /// Duration in seconds (must be > 0)
    pub duration: f32,
    /// Easing function
    pub easing: Easing,
}

impl<T: Interpolatable> Animation<T> {
    pub fn new(from: T, to: T, duration: f32, easing: Easing) -> Self {
        debug_assert!(duration > 0.0, "Animation duration must be positive");
        Self {
            from,
            to,
            duration,
            easing,
        }
    }
}

// ============================================================================
// Internal Active Animation Storage
// ============================================================================

/// Type-erased animation storage for Timeline.
///
/// Uses Box<dyn Any> for type erasure while maintaining type safety through
/// TypeId checks on retrieval.
struct ActiveAnimation {
    id: AnimationId,
    type_id: TypeId,
    from: Box<dyn Any + Send>,
    to: Box<dyn Any + Send>,
    duration: f32,
    easing: Easing,
    start_time: f64,
    /// Cached current value (updated during Timeline::update)
    current: Box<dyn Any + Send>,
    /// True if animation has completed (will be culled)
    finished: bool,
}

impl ActiveAnimation {
    fn new<T: Interpolatable>(id: AnimationId, anim: Animation<T>, start_time: f64) -> Self {
        let current = anim.from.clone();
        Self {
            id,
            type_id: TypeId::of::<T>(),
            from: Box::new(anim.from),
            to: Box::new(anim.to),
            duration: anim.duration,
            easing: anim.easing,
            start_time,
            current: Box::new(current),
            finished: false,
        }
    }

    /// Get the current interpolated value.
    fn get<T: Interpolatable>(&self) -> Option<T> {
        if self.type_id != TypeId::of::<T>() {
            return None;
        }
        self.current.downcast_ref::<T>().cloned()
    }

    /// Update animation value based on eased progress.
    /// Handles type erasure by checking TypeId for known types.
    fn update_value(&mut self, eased: f32) {
        // Check each supported type and perform the lerp
        if self.type_id == TypeId::of::<f32>() {
            let from = self.from.downcast_ref::<f32>().unwrap();
            let to = self.to.downcast_ref::<f32>().unwrap();
            let value = f32::lerp(from, to, eased);
            *self.current.downcast_mut::<f32>().unwrap() = value;
        } else if self.type_id == TypeId::of::<f64>() {
            let from = self.from.downcast_ref::<f64>().unwrap();
            let to = self.to.downcast_ref::<f64>().unwrap();
            let value = f64::lerp(from, to, eased);
            *self.current.downcast_mut::<f64>().unwrap() = value;
        } else if self.type_id == TypeId::of::<Point>() {
            let from = self.from.downcast_ref::<Point>().unwrap();
            let to = self.to.downcast_ref::<Point>().unwrap();
            let value = Point::lerp(from, to, eased);
            *self.current.downcast_mut::<Point>().unwrap() = value;
        } else if self.type_id == TypeId::of::<Color>() {
            let from = self.from.downcast_ref::<Color>().unwrap();
            let to = self.to.downcast_ref::<Color>().unwrap();
            let value = Color::lerp(*from, *to, eased);
            *self.current.downcast_mut::<Color>().unwrap() = value;
        }
        // Unknown types are silently ignored (their current value stays at from)
    }
}

// ============================================================================
// Timeline
// ============================================================================

/// Animation timeline: engine-owned registry of active animations.
///
/// The Timeline:
/// - Stores active animations
/// - Advances them based on `now_secs`
/// - Makes current values queryable by handle
/// - Retires finished animations
///
/// ANIM-INV-9: update() is allocation-free (uses swap_remove for culling).
pub struct Timeline {
    next_id: u64,
    active: Vec<ActiveAnimation>,
    /// Monotonic time of last update (for debugging)
    last_update_time: f64,
}

impl Default for Timeline {
    fn default() -> Self {
        Self::new()
    }
}

impl Timeline {
    /// Create a new empty timeline.
    pub fn new() -> Self {
        Self {
            next_id: 1,                     // Start at 1 so 0 can be "invalid"
            active: Vec::with_capacity(64), // Pre-allocate for common case
            last_update_time: 0.0,
        }
    }

    /// Start a new animation and return a handle to it.
    ///
    /// The animation will be updated during `Timeline::update()` and can be
    /// queried with `Timeline::get()`.
    pub fn start<T: Interpolatable>(&mut self, anim: Animation<T>) -> TransitionHandle {
        #[cfg(debug_assertions)]
        {
            debug_assert!(
                !is_layout_phase_active(),
                "ANIM-INV-4: Cannot start animation after layout begins"
            );
        }

        let id = AnimationId(self.next_id);
        self.next_id += 1;

        let active = ActiveAnimation::new(id, anim, self.last_update_time);
        self.active.push(active);

        TransitionHandle::new(id)
    }

    /// Cancel an animation by handle.
    ///
    /// The animation will be removed and `get()` will return None.
    pub fn cancel(&mut self, handle: TransitionHandle) {
        #[cfg(debug_assertions)]
        {
            debug_assert!(
                !is_layout_phase_active(),
                "ANIM-INV-4: Cannot cancel animation after layout begins"
            );
        }

        if let Some(pos) = self.active.iter().position(|a| a.id == handle.id) {
            self.active.swap_remove(pos);
        }
    }

    /// Update all animations to the current time.
    ///
    /// This must be called exactly once per frame, before layout.
    /// ANIM-INV-9: This method is allocation-free.
    pub fn update(&mut self, now_secs: f64) {
        #[cfg(debug_assertions)]
        {
            debug_assert!(
                !is_layout_phase_active(),
                "ANIM-INV-4: Cannot update timeline after layout begins"
            );
        }

        self.last_update_time = now_secs;

        // Update all animations and mark finished ones
        // We iterate by index to allow in-place mutation
        for anim in &mut self.active {
            let elapsed = (now_secs - anim.start_time) as f32;
            let progress = (elapsed / anim.duration).clamp(0.0, 1.0);
            let eased = anim.easing.apply(progress);

            // Type-erased lerp: we stored the type_id, but for update we need to
            // handle each type. Since we can't have a generic update without knowing
            // the type, we use a match on common types.
            anim.update_value(eased);

            if progress >= 1.0 {
                anim.finished = true;
            }
        }

        // Cull finished animations using swap_remove (allocation-free)
        let mut i = 0;
        while i < self.active.len() {
            if self.active[i].finished {
                self.active.swap_remove(i);
                // Don't increment i - the swapped element needs to be checked
            } else {
                i += 1;
            }
        }
    }

    /// Get the current interpolated value of an animation.
    ///
    /// Returns None if:
    /// - The animation has completed and been culled
    /// - The handle is invalid
    /// - The type parameter doesn't match the animation's type
    pub fn get<T: Interpolatable>(&self, handle: TransitionHandle) -> Option<T> {
        self.active
            .iter()
            .find(|a| a.id == handle.id)
            .and_then(|a| a.get::<T>())
    }

    /// Check if an animation is still active.
    pub fn is_active(&self, handle: TransitionHandle) -> bool {
        self.active.iter().any(|a| a.id == handle.id && !a.finished)
    }

    /// Returns true if there are any active animations.
    ///
    /// Used by the engine to determine if Animation frame reason should be set.
    pub fn has_active_animations(&self) -> bool {
        !self.active.is_empty()
    }

    /// Get the count of active animations (for debugging).
    #[allow(dead_code)]
    pub fn active_count(&self) -> usize {
        self.active.len()
    }
}

// ============================================================================
// AnimationContext (Stage 2.5: Capability Wrapper)
// ============================================================================

/// Narrow capability wrapper for animation start operations.
///
/// This struct encapsulates mutable access to the Timeline for starting
/// animations. It is explicitly provisional and not part of the core routing
/// architecture.
///
/// SPEC-HAL-021: Animation is a utility, not a first-class routing primitive.
/// This wrapper keeps animation-start capability isolated and optional.
pub struct AnimationContext<'a> {
    timeline: &'a mut Timeline,
}

impl<'a> AnimationContext<'a> {
    /// Create a new AnimationContext wrapping a mutable Timeline reference.
    pub fn new(timeline: &'a mut Timeline) -> Self {
        Self { timeline }
    }

    /// Start an animation and return a handle.
    ///
    /// The handle can be used with `Timeline::get()` or `PaintContext::get_animation()`
    /// to retrieve the current interpolated value.
    pub fn start<T: Interpolatable>(&mut self, animation: Animation<T>) -> TransitionHandle {
        self.timeline.start(animation)
    }

    /// Cancel an animation by handle.
    pub fn cancel(&mut self, handle: TransitionHandle) {
        self.timeline.cancel(handle);
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_easing_linear() {
        assert!((Easing::Linear.apply(0.0) - 0.0).abs() < 0.001);
        assert!((Easing::Linear.apply(0.5) - 0.5).abs() < 0.001);
        assert!((Easing::Linear.apply(1.0) - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_easing_ease_in() {
        assert!((Easing::EaseIn.apply(0.0) - 0.0).abs() < 0.001);
        assert!(Easing::EaseIn.apply(0.5) < 0.5); // Slower than linear
        assert!((Easing::EaseIn.apply(1.0) - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_easing_ease_out() {
        assert!((Easing::EaseOut.apply(0.0) - 0.0).abs() < 0.001);
        assert!(Easing::EaseOut.apply(0.5) > 0.5); // Faster than linear
        assert!((Easing::EaseOut.apply(1.0) - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_interpolatable_f32() {
        assert!((f32::lerp(&0.0, &10.0, 0.0) - 0.0).abs() < 0.001);
        assert!((f32::lerp(&0.0, &10.0, 0.5) - 5.0).abs() < 0.001);
        assert!((f32::lerp(&0.0, &10.0, 1.0) - 10.0).abs() < 0.001);
    }

    #[test]
    fn test_interpolatable_point() {
        let a = Point::new(0.0, 0.0);
        let b = Point::new(10.0, 20.0);
        let mid = Point::lerp(&a, &b, 0.5);
        assert!((mid.x - 5.0).abs() < 0.001);
        assert!((mid.y - 10.0).abs() < 0.001);
    }

    #[test]
    fn test_timeline_basic() {
        let mut timeline = Timeline::new();

        let anim = Animation::new(0.0f32, 100.0f32, 1.0, Easing::Linear);
        let handle = timeline.start(anim);

        assert!(timeline.is_active(handle));

        // At t=0, value should be 0
        timeline.update(0.0);
        let value: Option<f32> = timeline.get(handle);
        assert!(value.is_some());
        assert!((value.unwrap() - 0.0).abs() < 0.001);

        // At t=0.5, value should be 50
        timeline.update(0.5);
        let value: Option<f32> = timeline.get(handle);
        assert!((value.unwrap() - 50.0).abs() < 0.001);

        // At t=1.0, animation should complete
        timeline.update(1.0);
        // Value should be 100 at completion
        // But after update, finished animations are culled
        assert!(!timeline.is_active(handle));
    }

    #[test]
    fn test_timeline_cancel() {
        let mut timeline = Timeline::new();

        let anim = Animation::new(0.0f32, 100.0f32, 1.0, Easing::Linear);
        let handle = timeline.start(anim);

        assert!(timeline.is_active(handle));
        timeline.cancel(handle);
        assert!(!timeline.is_active(handle));
    }

    #[test]
    fn test_timeline_multiple_animations() {
        let mut timeline = Timeline::new();

        let anim1 = Animation::new(0.0f32, 100.0f32, 1.0, Easing::Linear);
        let anim2 = Animation::new(0.0f32, 200.0f32, 2.0, Easing::Linear);

        let h1 = timeline.start(anim1);
        let h2 = timeline.start(anim2);

        timeline.update(0.5);

        // anim1: 50% of 100 = 50
        let v1: f32 = timeline.get(h1).unwrap();
        assert!((v1 - 50.0).abs() < 0.001);

        // anim2: 25% of 200 = 50 (0.5s / 2.0s = 0.25)
        let v2: f32 = timeline.get(h2).unwrap();
        assert!((v2 - 50.0).abs() < 0.001);

        // At t=1.0, anim1 should complete but anim2 continues
        timeline.update(1.0);
        assert!(!timeline.is_active(h1));
        assert!(timeline.is_active(h2));

        // anim2: 50% of 200 = 100
        let v2: f32 = timeline.get(h2).unwrap();
        assert!((v2 - 100.0).abs() < 0.001);
    }
}
