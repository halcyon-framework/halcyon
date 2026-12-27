use super::{
    DisplayText, display_for,
    panel::inspection_geometry,
    state::{Panel, Recent, Selection},
};
use crate::{
    core::{
        app::anchored_popover,
        event::{FusedInputEvent, KeyCode, Modifiers, PhysicalKeyCode, WindowId},
        widget_tree::{NodeId, WidgetTree},
    },
    utils::id::TreeWidgetId,
};

pub(crate) struct InspectorInput;

#[derive(Clone, Copy)]
pub(super) struct InspectorPress {
    window:   WindowId,
    logical:  Option<char>,
    physical: PhysicalKeyCode,
}

impl InspectorPress {
    fn matches(self, other: Self) -> bool {
        self.window == other.window
            && if self.physical != PhysicalKeyCode::Unknown && other.physical != PhysicalKeyCode::Unknown {
                self.physical == other.physical
            } else {
                self.logical.is_some() && self.logical == other.logical
            }
    }

    fn from_key(window: WindowId, key: KeyCode, physical: PhysicalKeyCode) -> Self {
        let logical = match key {
            KeyCode::Character(logical) => Some(logical.to_ascii_lowercase()),
            _ => None,
        };
        Self { window, logical, physical }
    }
}

#[derive(Clone, Copy)]
enum Command {
    Toggle,
    Hover,
    Next,
    Previous,
    Preview,
}

impl Command {
    fn from_down(event: &FusedInputEvent) -> Option<(Self, InspectorPress)> {
        let &FusedInputEvent::KeyDown {
            window_id,
            key_code,
            physical_key,
            modifiers,
            repeat: false,
            reservation: None,
            ..
        } = event
        else {
            return None;
        };
        if modifiers
            != (Modifiers {
                ctrl:  true,
                shift: true,
                alt:   false,
                meta:  false,
            })
        {
            return None;
        }

        let press = InspectorPress::from_key(window_id, key_code, physical_key);
        let command = match press.logical? {
            'i' => Self::Toggle,
            'u' => Self::Hover,
            'j' => Self::Next,
            'k' => Self::Previous,
            'p' => Self::Preview,
            _ => return None,
        };
        Some((command, press))
    }
}

impl InspectorInput {
    pub(crate) fn is_command(event: &FusedInputEvent) -> bool {
        Command::from_down(event).is_some()
    }

    pub(crate) fn consumes_tail(tree: &WidgetTree, event: &FusedInputEvent, allowed: impl FnOnce() -> bool) -> bool {
        let (press, repeat) = match *event {
            FusedInputEvent::KeyDown {
                window_id,
                key_code,
                physical_key,
                repeat,
                ..
            } => (InspectorPress::from_key(window_id, key_code, physical_key), Some(repeat)),
            FusedInputEvent::KeyUp {
                window_id,
                key_code,
                physical_key,
                ..
            } => (InspectorPress::from_key(window_id, key_code, physical_key), None),
            FusedInputEvent::FocusChanged { window_id, focused: false, .. } => {
                tree.inspector_state.with_recording(|recording| {
                    for held in &mut recording.held {
                        if held.is_some_and(|press| press.window == window_id) {
                            *held = None;
                        }
                    }
                });
                return false;
            }
            _ => return false,
        };
        let owns_sequence = tree.inspector_state.with_recording(|recording| {
            let Some(held) = recording.held.iter_mut().find(|held| held.is_some_and(|previous| previous.matches(press))) else {
                return false;
            };
            if repeat != Some(true) {
                *held = None;
            }
            repeat != Some(false)
        }) == Some(true);
        owns_sequence && allowed()
    }

    pub(crate) fn handle(tree: &WidgetTree, event: &FusedInputEvent, root: NodeId, hovered: Option<TreeWidgetId>, focused: Option<TreeWidgetId>) -> bool {
        let Some((command, press)) = Command::from_down(event) else {
            return false;
        };
        let inspector = &tree.inspector_state;
        let panel = inspector.with_recording(|recording| recording.panel.clone()).flatten();
        let hover = || hovered.and_then(|owner| target_in_root(tree, owner, root));

        if let Some(panel) = panel {
            if !panel.root.is_live() || tree.widget_id_for_node(root) != Some(panel.root.owner()) {
                return false;
            }

            match command {
                Command::Toggle => inspector.set_enabled(false),
                Command::Preview => {
                    let Some(node) = live_selected_node(tree, &panel.selection, root) else {
                        return false;
                    };
                    let values = !panel.selection.values;
                    let display = values.then(|| display_for(tree, node, None)).flatten();
                    inspector.with_recording(|recording| {
                        if let Some(panel) = &mut recording.panel {
                            panel.selection.values = values;
                            panel.selection.display = display;
                        }
                    });
                }
                Command::Hover | Command::Next | Command::Previous => {
                    let node = match command {
                        Command::Hover => hover(),
                        Command::Next | Command::Previous => {
                            let selected = live_selected_node(tree, &panel.selection, root);
                            cycle(tree, root, selected, matches!(command, Command::Next))
                        }
                        _ => unreachable!(),
                    };
                    let Some(selection) = node.and_then(|node| select(tree, node)) else {
                        return false;
                    };
                    inspector.with_recording(|recording| {
                        if let Some(panel) = &mut recording.panel {
                            panel.selection = selection;
                        }
                    });
                }
            }
        } else {
            if !matches!(command, Command::Toggle) {
                return false;
            }

            // SPEC-HAL-426 INV-426-INPUT resolves hover and focus only inside this host.
            let node = hover().or_else(|| focused.and_then(|owner| target_in_root(tree, owner, root))).unwrap_or(root);
            let Some(root_mount) = tree.widget_id_for_node(root).and_then(|owner| tree.concrete_mount(owner)) else {
                return false;
            };
            let Some(selection) = select(tree, node) else {
                return false;
            };
            inspector.ensure_recording(|recording| {
                recording.panel = Some(Panel { root: root_mount, selection });
            });
            inspector.set_enabled(true);
        }

        // A matching repeat or Up belongs to this admitted Down, even if it closed the panel.
        inspector.with_recording(|recording| {
            recording.held[command as usize] = Some(press);
        });
        true
    }
}

fn select(tree: &WidgetTree, node: NodeId) -> Option<Selection> {
    let node = tree.node(node)?;
    if node.widget_layout_lease {
        return None;
    }

    let mount = tree.concrete_mount(node.id)?;
    let name = DisplayText::new(widget_type_name(node.widget.as_ref()));
    tree.inspector_state.ensure_recording(|recording| {
        let id = recording.issue_id()?;
        Some(Selection {
            id,
            mount,
            name,
            values: false,
            display: None,
            recent: Recent::default(),
        })
    })
}

fn live_selected_node(tree: &WidgetTree, selection: &Selection, root: NodeId) -> Option<NodeId> {
    if !selection.mount.is_live() {
        return None;
    }

    tree.find_node_by_widget_id(selection.mount.owner())
        .filter(|&node| tree.is_descendant_or_same(node, root) && tree.participates_in_frame(node))
}

fn widget_type_name(widget: &dyn crate::core::widget::Widget) -> &'static str {
    use crate::widgets::{
        button::Button,
        container::Container,
        flex::Flex,
        image_view::ImageView,
        label::Label,
        list::List,
        progress_bar::ProgressBar,
        readout::{LabelValueReadout, StatusBadge},
        screen_host::ScreenHost,
        scroll_area::ScrollArea,
        text_field::TextField,
    };
    let widget: &dyn std::any::Any = widget;
    // SPEC-HAL-426 INV-426-DATA identifies built-in types without calling application diagnostics.
    [
        (widget.is::<Label>(), "Label"),
        (widget.is::<StatusBadge>(), "StatusBadge"),
        (widget.is::<LabelValueReadout>(), "LabelValueReadout"),
        (widget.is::<ProgressBar>(), "ProgressBar"),
        (widget.is::<ImageView>(), "ImageView"),
        (widget.is::<TextField>(), "TextField"),
        (widget.is::<Button>(), "Button"),
        (widget.is::<Flex>(), "Flex"),
        (widget.is::<Container>(), "Container"),
        (widget.is::<ScreenHost>(), "ScreenHost"),
        (widget.is::<ScrollArea>(), "ScrollArea"),
        (widget.is::<List>(), "List"),
    ]
    .into_iter()
    .find_map(|(matches, name)| matches.then_some(name))
    .unwrap_or("Widget")
}

#[cfg(test)]
#[test]
fn inspector_uses_a_neutral_unclassified_widget_name() {
    let checkbox = crate::widgets::checkbox::Checkbox::new();
    assert_eq!(widget_type_name(&checkbox), "Widget");
}

fn target_in_root(tree: &WidgetTree, owner: TreeWidgetId, root: NodeId) -> Option<NodeId> {
    let node = tree.find_node_by_widget_id(owner)?;
    (tree.is_descendant_or_same(node, root) && visible(tree, node)).then_some(node)
}

fn visible(tree: &WidgetTree, node: NodeId) -> bool {
    tree.participates_in_frame(node)
        && tree.composite_presentation_visible(node)
        && !anchored_popover::contains(tree, node)
        && tree.get_absolute_paint_rect(node).is_some_and(|rect| rect.width > 0.0 && rect.height > 0.0)
        && inspection_geometry(tree, node, 1.0).is_none_or(|geometry| {
            geometry
                .rect
                .translate(-geometry.cumulative_scroll.0, -geometry.cumulative_scroll.1)
                .intersection(&geometry.clip)
                .is_some_and(|visible| visible.width > 0.0 && visible.height > 0.0)
        })
}

fn cycle(tree: &WidgetTree, root: NodeId, selected: Option<NodeId>, forward: bool) -> Option<NodeId> {
    let mut node = root;
    let mut first = None;
    let mut previous = None;
    let mut found = false;
    loop {
        if visible(tree, node) {
            if forward && found {
                return Some(node);
            }
            if Some(node) == selected {
                if !forward && previous.is_some() {
                    return previous;
                }
                found = true;
            }
            first = first.or(Some(node));
            previous = Some(node);
        }

        let Some(next) = preorder_successor(tree, node, root) else {
            return if forward { first } else { previous };
        };
        node = next;
    }
}

fn preorder_successor(tree: &WidgetTree, mut node: NodeId, root: NodeId) -> Option<NodeId> {
    let entry = tree.node(node)?;
    if tree.participates_in_frame(node)
        && let Some(child) = entry.first_child
    {
        return Some(child);
    }

    while node != root {
        let entry = tree.node(node)?;
        if let Some(sibling) = entry.next_sibling {
            return Some(sibling);
        }
        node = entry.parent?;
    }
    None
}
