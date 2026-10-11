#![cfg(target_os = "macos")]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{ClassType, DeclaredClass, declare_class, msg_send_id, mutability, sel};
use objc2_app_kit::{
    NSAlternateKeyMask, NSApplication, NSBackspaceCharacter, NSCarriageReturnCharacter,
    NSCommandKeyMask, NSControlKeyMask, NSControlStateValueOff, NSControlStateValueOn,
    NSDeleteCharacter, NSDownArrowFunctionKey, NSEndFunctionKey, NSEventModifierFlags,
    NSF1FunctionKey, NSF2FunctionKey, NSF3FunctionKey, NSF4FunctionKey, NSF5FunctionKey,
    NSF6FunctionKey, NSF7FunctionKey, NSF8FunctionKey, NSF9FunctionKey, NSF10FunctionKey,
    NSF11FunctionKey, NSF12FunctionKey, NSHomeFunctionKey, NSLeftArrowFunctionKey, NSMenu,
    NSMenuItem, NSPageDownFunctionKey, NSPageUpFunctionKey, NSRightArrowFunctionKey,
    NSShiftKeyMask, NSTabCharacter, NSUpArrowFunctionKey,
};
use objc2_foundation::{MainThreadMarker, NSObject, NSObjectProtocol, NSString};

use crate::core::event::{BindingKey, KeyCode};
use crate::model::menu_item::{MenuItem, MenuItemId};
use crate::model::menu_model::MenuModel;
use crate::platform::menu_host::MenuHost;
use crate::runtime::actions::{ActionRegistry, Shortcut};

const ESCAPE_KEY_EQUIVALENT: u32 = 0x001b;

#[derive(Clone)]
struct MenuTargetIvars {
    activations: Rc<RefCell<Vec<MenuItemId>>>,
}

declare_class!(
    struct HalcyonMenuTarget;

    unsafe impl ClassType for HalcyonMenuTarget {
        type Super = NSObject;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "HalcyonMenuTarget";
    }

    impl DeclaredClass for HalcyonMenuTarget {
        type Ivars = MenuTargetIvars;
    }

    unsafe impl NSObjectProtocol for HalcyonMenuTarget {}

    unsafe impl HalcyonMenuTarget {
        #[method(halcyonMenuItemActivated:)]
        fn halcyon_menu_item_activated(&self, sender: &NSMenuItem) {
            if !unsafe { sender.isEnabled() } {
                return;
            }
            let tag = unsafe { sender.tag() };
            if tag >= 0 {
                self.ivars().activations.borrow_mut().push(tag as MenuItemId);
            }
        }
    }
);

impl HalcyonMenuTarget {
    fn new(activations: Rc<RefCell<Vec<MenuItemId>>>, mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc();
        let this = this.set_ivars(MenuTargetIvars { activations });
        unsafe { msg_send_id![super(this), init] }
    }
}

pub struct MacOsMenuHost {
    activations: Rc<RefCell<Vec<MenuItemId>>>,
    target: Retained<HalcyonMenuTarget>,
    items: HashMap<MenuItemId, Retained<NSMenuItem>>,
    main_menu: Option<Retained<NSMenu>>,
    mtm: MainThreadMarker,
}

impl MacOsMenuHost {
    pub fn new() -> Self {
        let mtm =
            MainThreadMarker::new().expect("MacOsMenuHost must be created on the main thread");
        let activations = Rc::new(RefCell::new(Vec::new()));
        let target = HalcyonMenuTarget::new(Rc::clone(&activations), mtm);

        Self {
            activations,
            target,
            items: HashMap::new(),
            main_menu: None,
            mtm,
        }
    }

    fn project_title(
        &mut self,
        main_menu: &NSMenu,
        title: &str,
        items: &[MenuItem],
        model: &MenuModel,
        registry: &ActionRegistry,
    ) {
        let title_item = make_item(title, None, "");
        let submenu = make_menu(title, self.mtm);
        self.project_items(&submenu, items, model, registry);
        title_item.setSubmenu(Some(&submenu));
        main_menu.addItem(&title_item);
    }

    fn project_items(
        &mut self,
        menu: &NSMenu,
        items: &[MenuItem],
        model: &MenuModel,
        registry: &ActionRegistry,
    ) {
        for item in items {
            match item {
                MenuItem::Separator => {
                    let separator = NSMenuItem::separatorItem(self.mtm);
                    menu.addItem(&separator);
                }
                MenuItem::ActionRow {
                    id,
                    label,
                    disabled,
                    submenu,
                    ..
                } => {
                    let action_id = model.bound_action(*id);
                    let selector = action_id.map(|_| sel!(halcyonMenuItemActivated:));
                    let shortcut = action_id
                        .and_then(|bound| registry.actions.get(&bound))
                        .and_then(|action| action.shortcut)
                        .and_then(shortcut_projection);
                    let key = shortcut.as_ref().map(|(key, _)| key.as_str()).unwrap_or("");
                    let menu_item = make_item(label, selector, key);

                    unsafe {
                        menu_item.setTag(*id as isize);
                        menu_item.setEnabled(
                            model
                                .item_state(*id)
                                .map(|state| state.enabled)
                                .unwrap_or(!*disabled),
                        );
                        if selector.is_some() {
                            let target: &AnyObject = self.target.as_super().as_super();
                            menu_item.setTarget(Some(target));
                        }
                        if let Some(state) = model.item_state(*id).and_then(|state| state.checked) {
                            menu_item.setState(if state {
                                NSControlStateValueOn
                            } else {
                                NSControlStateValueOff
                            });
                        }
                    }

                    if let Some((_, modifiers)) = shortcut {
                        menu_item.setKeyEquivalentModifierMask(modifiers);
                    }

                    if let Some(children) = submenu {
                        let child_menu = make_menu(label, self.mtm);
                        self.project_items(&child_menu, children, model, registry);
                        menu_item.setSubmenu(Some(&child_menu));
                    }

                    menu.addItem(&menu_item);
                    self.items.insert(*id, menu_item);
                }
            }
        }
    }
}

impl MenuHost for MacOsMenuHost {
    fn install(&mut self, model: &MenuModel, registry: &ActionRegistry) {
        self.items.clear();

        let main_menu = make_menu("", self.mtm);
        let app = NSApplication::sharedApplication(self.mtm);
        install_application_menu(&main_menu, &app, self.mtm);
        for title in model.titles() {
            self.project_title(&main_menu, &title.title, &title.items, model, registry);
        }

        app.setMainMenu(Some(&main_menu));
        self.main_menu = Some(main_menu);
    }

    fn sync_item(&mut self, model: &MenuModel, id: MenuItemId) {
        let Some(item) = self.items.get(&id) else {
            return;
        };
        let Some(state) = model.item_state(id) else {
            return;
        };
        let Some(label) = model.item_label(id) else {
            return;
        };

        unsafe {
            item.setTitle(&NSString::from_str(label));
            item.setEnabled(state.enabled);
            if let Some(checked) = state.checked {
                item.setState(if checked {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });
            }
        }
    }

    fn drain_activations(&mut self) -> Vec<MenuItemId> {
        std::mem::take(&mut self.activations.borrow_mut())
    }

    fn occupies_in_window_bar(&self) -> bool {
        false
    }
}

fn make_menu(title: &str, mtm: MainThreadMarker) -> Retained<NSMenu> {
    let menu = unsafe { NSMenu::initWithTitle(mtm.alloc(), &NSString::from_str(title)) };
    unsafe {
        menu.setAutoenablesItems(false);
    }
    menu
}

fn install_application_menu(main_menu: &NSMenu, app: &NSApplication, mtm: MainThreadMarker) {
    let app_menu_item = make_item("", None, "");
    let app_menu = make_menu("", mtm);
    let quit_item = make_item("Quit", Some(sel!(terminate:)), "q");

    quit_item.setKeyEquivalentModifierMask(NSCommandKeyMask);
    unsafe {
        quit_item.setEnabled(true);
        let target: &AnyObject = app.as_super().as_super().as_super();
        quit_item.setTarget(Some(target));
    }

    app_menu.addItem(&quit_item);
    app_menu_item.setSubmenu(Some(&app_menu));
    main_menu.addItem(&app_menu_item);
}

fn make_item(
    title: &str,
    selector: Option<objc2::runtime::Sel>,
    key: &str,
) -> Retained<NSMenuItem> {
    unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            MainThreadMarker::new()
                .expect("NSMenuItem projection must be built on the main thread")
                .alloc(),
            &NSString::from_str(title),
            selector,
            &NSString::from_str(key),
        )
    }
}

fn shortcut_projection(shortcut: Shortcut) -> Option<(String, NSEventModifierFlags)> {
    if is_macos_reserved_shortcut(shortcut) {
        return None;
    }

    let BindingKey::Logical(logical_key) = shortcut.key else {
        return None;
    };
    let key = key_equivalent(logical_key)?;
    let mut modifiers = NSEventModifierFlags::empty();

    if shortcut.meta {
        modifiers |= NSCommandKeyMask;
    }
    if shortcut.ctrl {
        modifiers |= NSControlKeyMask;
    }
    if shortcut.alt {
        modifiers |= NSAlternateKeyMask;
    }
    if shortcut.shift {
        modifiers |= NSShiftKeyMask;
    }

    Some((key, modifiers))
}

fn is_macos_reserved_shortcut(shortcut: Shortcut) -> bool {
    matches!(
        shortcut,
        Shortcut {
            key: BindingKey::Logical(KeyCode::Character('q' | 'Q')),
            ctrl: false,
            alt: false,
            shift: false,
            meta: true,
        }
    )
}

fn key_equivalent(key: KeyCode) -> Option<String> {
    match key {
        KeyCode::Character(c) => Some(c.to_lowercase().collect()),
        KeyCode::Enter => private_key_equivalent(NSCarriageReturnCharacter),
        KeyCode::Tab => private_key_equivalent(NSTabCharacter),
        KeyCode::Backspace => private_key_equivalent(NSBackspaceCharacter),
        KeyCode::Delete => private_key_equivalent(NSDeleteCharacter),
        KeyCode::Left => private_key_equivalent(NSLeftArrowFunctionKey),
        KeyCode::Right => private_key_equivalent(NSRightArrowFunctionKey),
        KeyCode::Up => private_key_equivalent(NSUpArrowFunctionKey),
        KeyCode::Down => private_key_equivalent(NSDownArrowFunctionKey),
        KeyCode::Home => private_key_equivalent(NSHomeFunctionKey),
        KeyCode::End => private_key_equivalent(NSEndFunctionKey),
        KeyCode::PageUp => private_key_equivalent(NSPageUpFunctionKey),
        KeyCode::PageDown => private_key_equivalent(NSPageDownFunctionKey),
        KeyCode::Escape => private_key_equivalent(ESCAPE_KEY_EQUIVALENT),
        KeyCode::Space => Some(" ".to_string()),
        KeyCode::F1 => private_key_equivalent(NSF1FunctionKey),
        KeyCode::F2 => private_key_equivalent(NSF2FunctionKey),
        KeyCode::F3 => private_key_equivalent(NSF3FunctionKey),
        KeyCode::F4 => private_key_equivalent(NSF4FunctionKey),
        KeyCode::F5 => private_key_equivalent(NSF5FunctionKey),
        KeyCode::F6 => private_key_equivalent(NSF6FunctionKey),
        KeyCode::F7 => private_key_equivalent(NSF7FunctionKey),
        KeyCode::F8 => private_key_equivalent(NSF8FunctionKey),
        KeyCode::F9 => private_key_equivalent(NSF9FunctionKey),
        KeyCode::F10 => private_key_equivalent(NSF10FunctionKey),
        KeyCode::F11 => private_key_equivalent(NSF11FunctionKey),
        KeyCode::F12 => private_key_equivalent(NSF12FunctionKey),
        KeyCode::Unknown | KeyCode::Shift | KeyCode::Control | KeyCode::Alt | KeyCode::Meta => None,
    }
}

fn private_key_equivalent(key: u32) -> Option<String> {
    char::from_u32(key).map(|c| c.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmd_q_is_not_projected_as_halcyon_native_key_equivalent() {
        let shortcut = Shortcut::new(KeyCode::Character('q'), false, false, false, true);

        assert!(shortcut_projection(shortcut).is_none());
    }

    #[test]
    fn non_reserved_command_shortcut_projects() {
        let shortcut = Shortcut::new(KeyCode::Character('p'), false, false, false, true);

        assert!(shortcut_projection(shortcut).is_some());
    }
}
