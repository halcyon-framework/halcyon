//! Theme commands use the ordinary dropdown session and application theme owner.

use halcyon::{
    core::{app::AppContext, icon::IconId, theme::Theme},
    model::{
        dropdown_menu::{DropdownMenuHandle, SelectionSink, dropdown_menu_handle},
        menu_item::MenuItem,
    },
    widgets::dropdown_menu::DropdownMenu,
};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ThemeChoice {
    Light,
    Dark,
    System,
}

impl ThemeChoice {
    pub fn selected(app: &AppContext) -> Self {
        if app.is_system_theme() {
            Self::System
        } else if app.theme.is_dark() {
            Self::Dark
        } else {
            Self::Light
        }
    }

    pub fn apply(self, app: &mut AppContext) {
        if self == Self::selected(app) {
            return;
        }

        let density = app.theme.density;
        match self {
            Self::Light => app.set_theme(Theme::light_with_density(density)),
            Self::Dark => app.set_theme(Theme::dark_with_density(density)),
            Self::System => app.follow_system_theme(Theme::light_with_density(density), Theme::dark_with_density(density)),
        }
    }

    pub fn needs_palette_toggle(self, app: &AppContext) -> bool {
        match self {
            Self::Light => app.theme.is_dark(),
            Self::Dark => !app.theme.is_dark(),
            Self::System => false,
        }
    }
}

pub(super) struct ThemeMenu {
    controller: DropdownMenuHandle,
    selection:  SelectionSink,
    prepared:   Option<ThemeChoice>,
}

impl ThemeMenu {
    pub fn new() -> Self {
        let (controller, selection) = dropdown_menu_handle();

        Self {
            controller,
            selection,
            prepared: None,
        }
    }

    pub fn trigger(&self) -> DropdownMenu {
        DropdownMenu::new(Rc::clone(&self.controller), "Theme")
            .with_icon_trigger(IconId::SUN, IconId::MOON)
            .with_sdf_trigger()
    }

    pub fn prepare(&mut self, selected: ThemeChoice) -> Option<Vec<MenuItem>> {
        // An open offer keeps its exact menu session; only closed facts refresh.
        if self.controller.borrow().is_open() || self.prepared == Some(selected) {
            return None;
        }

        let items = [
            (300, "Light", ThemeChoice::Light),
            (301, "Dark", ThemeChoice::Dark),
            (302, "System", ThemeChoice::System),
        ]
        .into_iter()
        .map(|(id, label, choice)| MenuItem::ActionRow {
            id,
            label: label.into(),
            icon: (choice == selected).then_some(IconId::CHECK),
            shortcut: None,
            disabled: false,
            submenu: None,
        })
        .collect();
        self.prepared = Some(selected);

        Some(items)
    }

    pub fn take_choice(&self) -> Option<ThemeChoice> {
        match self.selection.take()? {
            300 => Some(ThemeChoice::Light),
            301 => Some(ThemeChoice::Dark),
            302 => Some(ThemeChoice::System),
            _ => None,
        }
    }
}
