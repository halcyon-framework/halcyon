#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    halcyon::platform::relative_pointer_macos_conformance::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("SPEC-HAL-362 conformance harness requires macOS");
    std::process::exit(1);
}
