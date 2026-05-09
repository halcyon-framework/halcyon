// SPEC-HAL-318: Tower — Agent Orchestration
//
// System module for autonomous UI exploration and testing.
// Bridges a running Halcyon app to a local LLM via the agent
// WebSocket, supervised by an external architect via MCP.

pub mod llm_client;
pub mod mock_data;
pub mod orchestrator;
pub mod playground_loop;
pub mod tower;
pub mod widget_factory;

pub use tower::{Tower, TowerConfig, TowerMode};
