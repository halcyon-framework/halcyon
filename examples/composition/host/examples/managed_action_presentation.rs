//! Independent ordinary managed action presentation, with a stock Button peer.
use halcyon::core::app::{App, AppConfig};
use halcyon_composition_components::managed_action::{CreditHost, CreditScreen};

fn main() {
    App::new(AppConfig::new("Independent managed action presentation").with_size(780.0, 340.0)).run(CreditScreen::new(CreditHost::default()));
}
