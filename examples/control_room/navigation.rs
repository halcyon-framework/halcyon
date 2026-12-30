//! Ordinary screen actions and Normal bindings; editor input keeps framework precedence.

use super::model::Page;
use halcyon::{
    core::event::{BindingKey, PhysicalKeyCode},
    runtime::{
        actions::{ActionClaim, ActionDefinition, ActionFacts, ActionId, ActionKey, ActionRefusal, ActionRequest, ActionSubject},
        binding_registry::{Binding, BindingLayer, BindingPriority, InputPattern},
    },
};

const KEYS: [ActionKey<()>; 5] = [
    ActionKey::unit(ActionId(10501)),
    ActionKey::unit(ActionId(10502)),
    ActionKey::unit(ActionId(10503)),
    ActionKey::unit(ActionId(10504)),
    ActionKey::unit(ActionId(10505)),
];

/// Each explicit chooser invocation owns a fresh stock context-menu session.
/// The application qualifies one selected row against that invocation's sheet.
pub(super) struct SheetMenu {
    trigger: halcyon::core::widget_tree::WidgetHandle<halcyon::widgets::button::Button>,
    active:  Option<(Page, halcyon::model::context_menu::ContextMenuHandle, halcyon::model::context_menu::SelectionSink)>,
}

impl SheetMenu {
    pub fn new(trigger: halcyon::core::widget_tree::WidgetHandle<halcyon::widgets::button::Button>) -> Self {
        Self { trigger, active: None }
    }

    pub fn show(&mut self, cx: &mut halcyon::core::app::ScreenContext<'_>, page: Page) -> Result<(), String> {
        use halcyon::{
            model::{
                context_menu::{Anchor, context_menu_handle},
                menu_item::MenuItem,
            },
            widgets::context_menu::ContextMenuScreen,
        };

        let tree = cx.tree.as_deref().ok_or("The current sheet tree is unavailable")?;
        let node = tree.resolve_widget(&self.trigger).map_err(|error| error.to_string())?;
        let rect = tree.get_absolute_paint_rect(node).ok_or("The sheet chooser has no presented rectangle")?;
        let (handle, sink) = context_menu_handle();
        let items = Page::ALL
            .into_iter()
            .map(|candidate| MenuItem::ActionRow {
                id:       candidate.number() as u32,
                label:    format!("{:02} {}", candidate.number(), candidate.title()),
                icon:     (candidate == page).then_some(halcyon::core::icon::IconId::CHECK),
                shortcut: Some(format!("Ctrl+Shift+{}", candidate.number())),
                disabled: false,
                submenu:  None,
            })
            .collect();
        handle.borrow_mut().show(Anchor::Rect(rect), items);
        cx.nav_open_modal(Box::new(ContextMenuScreen::new(handle.clone())));
        self.active = Some((page, handle, sink));
        Ok(())
    }

    pub fn take_page(&mut self, current: Page) -> Option<Page> {
        let (subject, handle, sink) = self.active.as_ref()?;
        let selected = sink.take();
        if handle.borrow().is_open() {
            return None;
        }

        let page = selected.filter(|_| *subject == current).and_then(|id| Page::from_number(id as usize));
        self.active = None;
        page
    }
}

pub(super) const DEFINITIONS: &[ActionDefinition] = &[
    KEYS[0].definition("control-room.anatomy", "01 Widget anatomy", "Open the control-state sheet", "Control Room"),
    KEYS[1].definition("control-room.rows", "02 Fields and rows", "Open the aligned parameter sheet", "Control Room"),
    KEYS[2].definition("control-room.forms", "03 Forms", "Open the complete forms sheet", "Control Room"),
    KEYS[3].definition("control-room.console", "04 Complex composition", "Open the live console", "Control Room"),
    KEYS[4].definition("control-room.density", "05 Density and nesting", "Open the density comparisons", "Control Room"),
];

pub(super) fn install(app: &mut halcyon::core::app::AppContext) {
    let registry = &mut app.registry.binding_registry;
    registry.remove_by_tag("control-room.sheets");
    for (index, key) in KEYS.into_iter().enumerate() {
        registry.add(Binding {
            pattern:   sheet_pattern(index),
            action_id: key.id(),
            layer:     BindingLayer::App,
            priority:  BindingPriority::Normal,
            tag:       Some("control-room.sheets"),
        });
    }
}

fn sheet_pattern(index: usize) -> InputPattern {
    use PhysicalKeyCode::*;
    InputPattern {
        key:   BindingKey::Physical([Digit1, Digit2, Digit3, Digit4, Digit5][index]),
        ctrl:  true,
        shift: true,
        alt:   false,
        meta:  false,
    }
}

pub(super) fn page(request: &ActionRequest) -> Option<Page> {
    KEYS.iter().position(|key| key.arguments(request).is_some()).map(|index| Page::ALL[index])
}

pub(super) fn claim(request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
    let Some(page) = page(request) else { return ActionClaim::Absent };
    if subject.is_some_and(|subject| subject.value::<Page>() != Some(&page)) {
        return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
    }

    ActionClaim::present(ActionSubject::new(page), ActionFacts::enabled())
}

#[cfg(test)]
mod tests {
    use super::*;
    use halcyon::{
        core::{
            composition::{mount, widget},
            math::RectF,
            widget_tree::WidgetTree,
        },
        model::{
            context_menu::{Anchor, context_menu_handle},
            menu_item::MenuItem,
        },
        widgets::{button::Button, flex::Flex},
    };

    #[test]
    fn control_room_window_navigation_uses_normal_physical_keys_without_proximity_modifiers() {
        for index in 0..5 {
            let pattern = sheet_pattern(index);
            assert!(pattern.ctrl && pattern.shift && !pattern.alt && !pattern.meta);
            assert!(matches!(pattern.key, BindingKey::Physical(_)), "Shift must not change the digit's logical key into punctuation");
        }
        assert_ne!(sheet_pattern(0).key, sheet_pattern(4).key);
    }

    #[test]
    fn control_room_concluding_chooser_takes_one_row_from_the_current_invocation() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let trigger = mount(&mut tree, root, widget(Button::with_text("Choose sheet")).capture()).unwrap();
        let mut chooser = SheetMenu::new(trigger);
        let invocation = || {
            let (handle, sink) = context_menu_handle();
            handle.borrow_mut().show(
                Anchor::Rect(RectF::new(16.0, 7.0, 240.0, 26.0)),
                vec![MenuItem::ActionRow {
                    id:       4,
                    label:    "04 Complex composition".into(),
                    icon:     None,
                    shortcut: None,
                    disabled: false,
                    submenu:  None,
                }],
            );
            (Page::Forms, handle, sink)
        };
        chooser.active = Some(invocation());
        chooser.active.as_ref().unwrap().1.borrow_mut().select(4);
        assert_eq!(chooser.take_page(Page::Forms), Some(Page::Console));
        assert_eq!(chooser.take_page(Page::Forms), None);

        chooser.active = Some(invocation());
        chooser.active.as_ref().unwrap().1.borrow_mut().select(4);
        assert_eq!(chooser.take_page(Page::Rows), None, "a stale invocation cannot navigate another sheet");

        chooser.active = Some(invocation());
        chooser.active.as_ref().unwrap().1.borrow_mut().dismiss();
        assert_eq!(chooser.take_page(Page::Forms), None);
        assert!(chooser.active.is_none());
    }
}
