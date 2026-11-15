// SPEC-HAL-318: Tower — Agent Orchestration
//
// System module for autonomous UI exploration and testing.
// Bridges a running Halcyon app to a local LLM via the agent
// WebSocket, supervised by an external architect via MCP.

#[cfg(not(target_arch = "wasm32"))]
pub mod llm_client;
pub mod mock_data;
#[cfg(not(target_arch = "wasm32"))]
pub mod orchestrator;
#[cfg(not(target_arch = "wasm32"))]
pub mod playground_loop;
#[cfg(not(target_arch = "wasm32"))]
pub mod tower;
pub mod widget_factory;

#[cfg(not(target_arch = "wasm32"))]
pub use tower::{Tower, TowerConfig, TowerMode};
