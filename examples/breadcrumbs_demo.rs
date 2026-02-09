// RFC-HAL-220: Breadcrumbs Demo
// RFC-HAL-018: Uses App + Screen pattern
//
// Demonstrates:
// - External path ownership (Breadcrumbs do not own path)
// - Navigation intent emission to external sink
// - Current crumb non-interactive (INV-C2)
// - Disabled crumb behavior (INV-F2)
// - Optional dropdown on current crumb (INV-C3)
// - Keyboard navigation: Tab focuses, Left/Right navigates, Enter/Space activates
// - No routing inside Breadcrumbs (INV-A1)

use std::cell::Cell;
use std::rc::Rc;

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::widget::Widget;
use halcyon::model::breadcrumbs::{BreadcrumbsSink, breadcrumbs_sink};
use halcyon::model::dropdown_menu::{DropdownMenuHandle, dropdown_menu_handle};
use halcyon::model::menu_item::{MenuItem, MenuItemId};
use halcyon::prelude::*;
use halcyon::widgets::breadcrumbs::{Breadcrumbs, CrumbId};
use halcyon::widgets::divider::Divider;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== Breadcrumbs Demo (RFC-HAL-220) ===");
    println!(
        "Click a past crumb to navigate. Tab to focus, Left/Right to navigate, Enter/Space to activate."
    );
    println!("Current crumb 'Laptops' has a dropdown (click or Enter to open).");
    println!("Crumb 'Archived' is disabled (inert).");
    println!("Escape to exit");
    println!("======================================\n");

    let app = App::new(AppConfig::new("Breadcrumbs Demo").with_size(600.0, 300.0));
    app.run(BreadcrumbsDemoScreen::new());
}

fn label_for_id(id: u32) -> &'static str {
    match id {
        1 => "Home",
        2 => "Library",
        3 => "Archived",
        4 => "Laptops",
        _ => "Unknown",
    }
}

struct BreadcrumbsDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
    sink: BreadcrumbsSink,
    current_crumb: Option<CrumbId>,
    last_event: Option<String>,
    dropdown_handle: DropdownMenuHandle,
    dropdown_sink: Rc<Cell<Option<MenuItemId>>>,
}

impl BreadcrumbsDemoScreen {
    fn new() -> Self {
        let sink = breadcrumbs_sink();
        let (dropdown_handle, dropdown_sink) = dropdown_menu_handle();
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
            sink,
            current_crumb: Some(CrumbId(4)),
            last_event: None,
            dropdown_handle,
            dropdown_sink,
        }
    }
}

impl Screen for BreadcrumbsDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Flex::column()));

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(24.0)), None, 0);
        cx.tree.add_child(
            root,
            Box::new(Label::new("Breadcrumbs Demo (RFC-HAL-220)")),
            None,
            1,
        );
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(4.0)), None, 2);
        cx.tree
            .add_child(root, Box::new(Divider::horizontal()), None, 3);
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 4);

        // Breadcrumbs — externally wired, no routing ownership
        let mut breadcrumbs = Breadcrumbs::new(self.sink.clone());
        breadcrumbs.set_crumbs(&[
            (CrumbId(1), "Home", true),
            (CrumbId(2), "Library", true),
            (CrumbId(3), "Archived", false),
            (CrumbId(4), "Laptops", true),
        ]);
        breadcrumbs.set_current_crumb(self.current_crumb);

        // Optional dropdown on current crumb (INV-C3)
        breadcrumbs.enable_dropdown(
            self.dropdown_handle.clone(),
            self.dropdown_sink.clone(),
            vec![
                MenuItem::ActionRow {
                    id: 1,
                    label: "Home".to_string(),
                },
                MenuItem::ActionRow {
                    id: 2,
                    label: "Library".to_string(),
                },
            ],
        );

        cx.tree.add_child(root, Box::new(breadcrumbs), None, 5);

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 6);

        // Status: current crumb
        let current_label = match self.current_crumb {
            Some(id) => format!("Current crumb: {} (id={})", label_for_id(id.0), id.0),
            None => "No current crumb".to_string(),
        };
        cx.tree
            .add_child(root, Box::new(Label::new(&current_label)), None, 7);

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(8.0)), None, 8);

        // Status: last navigation event
        let event_label = match &self.last_event {
            Some(msg) => msg.clone(),
            None => "No navigation yet".to_string(),
        };
        cx.tree
            .add_child(root, Box::new(Label::new(&event_label)), None, 9);

        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(16.0)), None, 10);
        cx.tree
            .add_child(root, Box::new(Label::new("Escape to exit")), None, 11);

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        // Poll navigation intent sink
        if let Some(id) = self.sink.take() {
            let label = label_for_id(id.0);
            println!("NavigateTo: {} (id={})", label, id.0);
            self.last_event = Some(format!("Navigated to: {} (id={})", label, id.0));
            self.needs_rebuild = true;
        }

        match event {
            FusedInputEvent::KeyDown {
                key_code: KeyCode::Escape,
                ..
            } => {
                cx.request_exit();
                true
            }
            _ => false,
        }
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
