//! Engine-owned animation lifetimes and routing capability.
//!
//! [`TransitionLayer`] owns the primary widget-animation timeline. The engine
//! supplies each admitted frame's captured time and retains frame scheduling;
//! the timeline never requests a frame.
//!
//! Widgets retain transition handles. Routing receives a scoped animation
//! context when animation is allowed, without acquiring the timeline's lifetime
//! or policy ownership (SPEC-HAL-021, INV-TL-1 through INV-TL-4).

mod transition_layer;

pub use transition_layer::TransitionLayer;
