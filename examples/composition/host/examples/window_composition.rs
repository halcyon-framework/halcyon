use halcyon::core::app::App;

fn main() {
    let (config, screen) = halcyon_composition_host::window_application();
    App::new(config).run(screen);
}
