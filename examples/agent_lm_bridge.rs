// SPEC-HAL-318: Tower agent demo — standalone mode.
//
// Runs Tower as a standalone bridge between LM Studio and a
// running Halcyon agent_demo. For embedded mode, use
// AppConfig::with_tower() instead.
//
// Usage:
//   1. Start LM Studio with a model loaded
//   2. cargo run --example agent_demo
//   3. cargo run --example agent_lm_bridge

use halcyon::agent::{Tower, TowerConfig};

fn main() {
    println!("=== Tower Agent Bridge (SPEC-HAL-318) ===");

    let tower = Tower::new(TowerConfig::default());
    let handle = tower.spawn();

    // Wait for Tower to finish or Ctrl+C
    while handle.is_running() {
        std::thread::sleep(std::time::Duration::from_millis(500));
    }

    println!("[main] Tower finished.");
}
