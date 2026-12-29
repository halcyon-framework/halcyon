//! Dedicated editor grips and targets on the ordinary drag path.

use std::{
    any::{Any, TypeId},
    rc::Rc,
};

use halcyon::{
    core::{
        event::{Event, EventPhase, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::RectF,
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    prelude::{Button, WidgetInternalId},
};
use halcyon_wireframe::{Command, Design, Key, Slot};

/// Stable gap evidence. A move resolves the ordinal after removing its source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Gap {
    Before(Key),
    End,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Target {
    pub stamp: u64,
    pub slot:  Slot,
    pub gap:   Gap,
}

impl Target {
    pub fn location(&self, design: &Design, moving: Option<&Key>) -> Result<halcyon_wireframe::Location, String> {
        let entries = design.children(&self.slot).map_err(|error| error.to_string())?;
        match &self.gap {
            Gap::End => Ok(self.slot.clone().append()),
            Gap::Before(anchor) => {
                let index = entries
                    .iter()
                    .position(|node| &node.key == anchor)
                    .ok_or("The sibling at this gap is no longer present")?;
                let before = entries[..index].iter().filter(|node| Some(&node.key) != moving).count();

                Ok(self.slot.clone().at(before))
            }
        }
    }

    pub fn caption(&self, design: &Design) -> String {
        match &self.gap {
            Gap::Before(key) => format!("Before {key}"),
            Gap::End => format!("At end · {}", design.children(&self.slot).map_or(0, |entries| entries.len())),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Token {
    pub stamp: u64,
    pub key:   Key,
}

pub(super) fn resolve_drop(design: &Design, stamp: u64, source: Token, destination: &Target) -> Result<Command, String> {
    // SPEC-HAL-319A INV-319A-SETTLE: both halves come from the same
    // displayed document occurrence. Neither a stale key nor a stale gap rebinds.
    if stamp != source.stamp || stamp != destination.stamp {
        return Err("The design changed during this drag".into());
    }
    if design.location(&source.key).is_none() {
        return Err("The drag source is no longer a movable entry".into());
    }
    let to = destination.location(design, Some(&source.key))?;

    Ok(Command::MoveWidget { key: source.key, to })
}

pub(super) struct Grip {
    visual: Button,
    token:  Token,
}

impl Grip {
    pub fn new(token: Token) -> Self {
        Self {
            visual: Button::with_text("Drag").with_inline_chrome(),
            token,
        }
    }
}

impl WidgetDowncast for Grip {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Widget for Grip {
    fn id(&self) -> WidgetInternalId {
        self.visual.id()
    }

    fn update(&mut self, dt: f32, cx: &mut UpdateContext) {
        // Button publishes its themed appearance during Update. The grip owns input.
        self.visual.update(dt, cx);
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        self.visual.layout(cx, constraints, children)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        self.visual.paint(cx, rect, children);
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase == EventPhase::Target
            && let Event::Pointer(pointer) = event
            && pointer.kind == PointerEventKind::Down
            && pointer.button == Some(PointerButton::Primary)
        {
            cx.capture_pointer(PointerButton::Primary);
            return true;
        }

        false
    }

    fn drag_payload(&self) -> Option<Box<dyn Any>> {
        Some(Box::new(self.token.clone()))
    }
}

pub(super) struct DropZone {
    visual:  Button,
    deliver: Rc<dyn Fn(Token)>,
}

impl DropZone {
    pub fn new(label: String, deliver: impl Fn(Token) + 'static) -> Self {
        Self {
            visual:  Button::with_text(label).with_inline_chrome(),
            deliver: Rc::new(deliver),
        }
    }
}

impl WidgetDowncast for DropZone {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Widget for DropZone {
    fn id(&self) -> WidgetInternalId {
        self.visual.id()
    }

    fn update(&mut self, dt: f32, cx: &mut UpdateContext) {
        self.visual.update(dt, cx);
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        self.visual.layout(cx, constraints, children)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        self.visual.paint(cx, rect, children);
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn accepts_drop(&self, kind: TypeId) -> bool {
        kind == TypeId::of::<Token>()
    }

    fn on_drop(&mut self, payload: Box<dyn Any>) -> bool {
        match payload.downcast::<Token>() {
            Ok(token) => {
                (self.deliver)(*token);
                true
            }
            Err(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halcyon::prelude::{Flex, TextField, WidgetTree};
    use halcyon_wireframe::{LiveDocument, Node, WidgetKind};
    use std::{cell::RefCell, rc::Rc};

    #[test]
    fn dedicated_hooks_emit_only_admitted_drop_data_and_settlement_moves_the_live_field() {
        let mut design = Design::blank();
        let original = Node::new("field", WidgetKind::TextField.defaults());
        let form = Node::new("form", WidgetKind::FormSection.defaults()).with_slot("content", vec![original]);
        let second = Node::new("second", WidgetKind::FormSection.defaults());
        design.root.slots.insert("content".into(), vec![form, second]);
        let mut tree = WidgetTree::new();
        let parent = tree.create_root(Box::new(Flex::column()), None, 0);
        let host = tree.widget_handle::<Flex>(parent).unwrap();
        let mut live = LiveDocument::mount(&mut tree, &host, design).unwrap();
        let key = Key::from("field");
        let mounted = tree.typed_widget_handle::<TextField>(live.control(&key).unwrap()).unwrap();
        tree.set_text_field_text(&mounted, "Last edit").unwrap();

        let grip = Grip::new(Token { stamp: 10, key: key.clone() });
        let received = Rc::new(RefCell::new(None));
        let mut zone = DropZone::new("Drop at start".into(), {
            let received = received.clone();
            move |token| *received.borrow_mut() = Some(token)
        });
        assert!(!zone.accepts_drop(TypeId::of::<usize>()));
        assert!(!zone.on_drop(Box::new(2usize)));
        assert!(received.borrow().is_none());
        assert!(zone.accepts_drop(TypeId::of::<Token>()));
        assert!(zone.on_drop(grip.drag_payload().unwrap()));
        let token = received.borrow_mut().take().unwrap();
        let target = Target {
            stamp: 10,
            slot:  Slot::content("second"),
            gap:   Gap::End,
        };
        assert!(resolve_drop(live.design(), 11, token.clone(), &target).is_err());
        let missing = Target {
            gap: Gap::Before(Key::from("removed")),
            ..target.clone()
        };
        assert!(resolve_drop(live.design(), 10, token.clone(), &missing).is_err());
        assert_eq!(live.design().location(&key), Some(Slot::content("form").at(0)));

        let command = resolve_drop(live.design(), 10, token, &target).unwrap();
        live.execute(&mut tree, command).unwrap();
        assert_eq!(live.design().location(&key), Some(Slot::content("second").at(0)));
        assert_eq!(tree.read_widget(&mounted, |field| field.text().to_owned()).unwrap(), "Last edit");
    }
}
