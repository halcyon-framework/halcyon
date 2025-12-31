//! Model layer for UI-agnostic data structures and controllers.
//!
//! This module contains:
//! - Column structure controller (RFC-HAL-??? Stage 14)
//!
//! # Design Principles
//!
//! - No UI concepts (widgets, events, rendering)
//! - No geometry or layout
//! - Pure data manipulation
//! - Deterministic and testable

pub mod column_controller;

pub use column_controller::*;
