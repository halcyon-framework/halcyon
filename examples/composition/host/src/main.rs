fn main() {
    let (config, screen) = halcyon_composition_host::application();
    halcyon::core::app::App::new(config).run(screen);
}
