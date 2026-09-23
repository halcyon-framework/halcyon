#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    match std::env::args().nth(1).as_deref() {
        None => halcyon::platform::relative_pointer_macos_conformance::run(),
        #[cfg(debug_assertions)]
        Some("--engine") if std::env::args().len() == 2 => {
            halcyon::platform::relative_pointer_macos_conformance::run_engine()
        }
        _ => Err("use the default native capture or the debug-only --engine mode".into()),
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("SPEC-HAL-362 conformance harness requires macOS");
    std::process::exit(1);
}
