//! SPEC-HAL-084: Pass Executor Implementations
//!
//! Concrete pass executors for the RenderGraph. Each executor implements
//! PassExecutor and encodes GPU commands for a specific rendering pass.

pub mod background_prepass;
pub mod main_pass;

pub use background_prepass::BackgroundPrepassExecutor;
pub use main_pass::MainPassExecutor;
