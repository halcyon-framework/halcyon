use super::*;
use crate::core::event::{PhysicalKeyCode, UiInteractionPolicy};
use crate::core::layout::{Alignment, FlexParams};
use crate::model::dropdown_menu::{DropdownMenuHandle, SelectionSink, dropdown_menu_handle};
use crate::model::menu_item::MenuItem;
use crate::widgets::{button::Button, dropdown_menu::DropdownMenu, flex::Flex};

struct CommandScreen {
    host: ScreenHost,
    nodes: Rc<Cell<Option<[NodeId; 3]>>>,
    handles: [DropdownMenuHandle; 2],
    background: Rc<Cell<usize>>,
}
impl Screen for CommandScreen {
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(
            Flex::row()
                .with_spacing(8.0)
                .with_align_items(Alignment::Start),
        ));
        let menus = ["Actions", "Sort"]
            .into_iter()
            .enumerate()
            .map(|(index, caption)| {
                let mut menu = DropdownMenu::new(self.handles[index].clone(), caption);
                menu.set_actions(
                    (0..3)
                        .map(|item| MenuItem::ActionRow {
                            id: 7 + item,
                            label: format!("Command {item}"),
                            icon: None,
                            shortcut: None,
                            disabled: item == 1,
                            submenu: None,
                        })
                        .collect(),
                );
                let node = cx.tree.add_child(root, Box::new(menu), None, 0);
                cx.tree.set_flex(node, FlexParams::fixed(90.0));
                node
            })
            .collect::<Vec<_>>();
        let calls = self.background.clone();
        let button = cx.tree.add_child(
            root,
            Box::new(Button::with_text("Background").on_click(move || calls.set(calls.get() + 1))),
            None,
            0,
        );
        cx.tree.set_flex(button, FlexParams::fixed(100.0));
        self.nodes.set(Some([menus[0], menus[1], button]));
        &mut self.host
    }
    fn handle_input(&mut self, _: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
        false
    }
}

fn fixture(
    policy: UiInteractionPolicy,
    modal: bool,
) -> (
    BrowserInputOrderFixture,
    [NodeId; 3],
    [DropdownMenuHandle; 2],
    [SelectionSink; 2],
    Rc<Cell<usize>>,
) {
    let mut f = BrowserInputOrderFixture::new();
    f.router.handle_engine_action(
        &mut f.tree,
        crate::runtime::actions::ActionId::RELEASE_CAPTURE,
        Some(f.root),
        f.domains.primary_state_mut(),
        &mut f.text,
        None,
    );
    f.domains = InteractionDomains::with_ui_interaction_policy(policy);
    let (a, sa) = dropdown_menu_handle();
    let (b, sb) = dropdown_menu_handle();
    let handles = [a, b];
    let sinks = [sa, sb];
    let nodes = Rc::new(Cell::new(None));
    let background = Rc::new(Cell::new(0));
    let screen = Box::new(CommandScreen {
        host: ScreenHost::new(),
        nodes: nodes.clone(),
        handles: handles.clone(),
        background: background.clone(),
    });
    if modal {
        f.app.open_modal(screen);
    } else {
        f.app.push_screen(screen);
    }
    f.app.rebuild_active_view(&mut f.tree);
    frame(&mut f);
    (f, nodes.get().unwrap(), handles, sinks, background)
}

fn frame(f: &mut BrowserInputOrderFixture) -> RetainedSceneTestFrame {
    frame_size(f, 320.0, 180.0)
}
fn frame_size(f: &mut BrowserInputOrderFixture, width: f32, height: f32) -> RetainedSceneTestFrame {
    RetainedSceneTestHarness::new().frame_with_appearance(
        &mut f.tree,
        f.root,
        Constraints::tight(Size::new(width, height)),
        &Theme::default(),
        &mut f.text,
        &crate::core::icons::builtin_registry(),
        &f.domains,
        WindowId::PRIMARY,
    )
}

fn command(
    id: crate::model::menu_item::MenuItemId,
    label: &str,
    submenu: Option<Vec<MenuItem>>,
    disabled: bool,
) -> MenuItem {
    MenuItem::ActionRow {
        id,
        label: label.into(),
        icon: None,
        shortcut: None,
        submenu,
        disabled,
    }
}
fn cascade() -> Vec<MenuItem> {
    vec![
        command(
            100,
            "Sort by",
            Some(vec![
                command(11, "Task", None, false),
                command(12, "Priority", None, true),
                command(13, "Due date", None, false),
            ]),
            false,
        ),
        command(
            200,
            "Direction",
            Some(vec![
                command(21, "Ascending", None, false),
                command(22, "Descending", None, false),
            ]),
            false,
        ),
        command(300, "Empty", Some(Vec::new()), false),
        command(
            400,
            "Disabled",
            Some(vec![command(41, "Never", None, false)]),
            true,
        ),
    ]
}
fn install_cascade(f: &mut BrowserInputOrderFixture, node: NodeId) {
    f.tree
        .node_mut(node)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<DropdownMenu>()
        .unwrap()
        .set_actions(cascade());
}

#[test]
fn dropdown_menu_app_third_level_icon_alignment_and_leaf_once() {
    use crate::core::icon::IconId;
    fn labels(nodes: &[SceneNode], out: &mut Vec<crate::core::scene::TextNode>) {
        for node in nodes {
            match node {
                SceneNode::Text(text) => out.push(text.clone()),
                SceneNode::RetainedFragment(node) => labels(&node.children, out),
                SceneNode::Clip(node) => labels(&node.children, out),
                SceneNode::Scroll(node) => labels(&node.children, out),
                SceneNode::Layer(node) => labels(&node.children, out),
                _ => {}
            }
        }
    }
    for width in [640.0, 320.0] {
        let (mut f, nodes, handles, sinks, background) =
            fixture(UiInteractionPolicy::NavigationAndCapture, false);
        let mut ascending = command(720, "Ascending", None, false);
        if let MenuItem::ActionRow { icon, .. } = &mut ascending { *icon = Some(IconId::CHECK); }
        let items = vec![command(700, "Field and direction", Some(vec![command(710, "Task",
            Some(vec![ascending, command(721, "Descending", None, false)]), false)]), false)];
        f.tree.node_mut(nodes[1]).unwrap().widget.as_any_mut().downcast_mut::<DropdownMenu>()
            .unwrap().set_actions(items);
        frame_size(&mut f, width, 180.0);
        let trigger = point(&f, nodes[1]);
        pointer(&mut f, trigger, true);
        pointer(&mut f, trigger, false);
        let root = menu_rect(&frame_size(&mut f, width, 180.0), 0);
        motion(&mut f, Point::new(root.x + 10.0, root.y + 12.0));
        let child = menu_rect(&frame_size(&mut f, width, 180.0), 1);
        assert_eq!(child.x < root.x, width == 320.0, "the actual prepared expansion side");
        motion(&mut f, Point::new(child.x + 10.0, child.y + 12.0));
        let ready = frame_size(&mut f, width, 180.0);
        let leaf_panel = menu_rect(&ready, 2);
        assert_eq!(handles[1].borrow().surface().level_count(), 3);
        assert_eq!(sinks[1].get(), None, "both branches are navigation only");
        let mut texts = Vec::new();
        labels(&ready.scene_root, &mut texts);
        let asc = texts.iter().find(|text| text.text == "Ascending").unwrap();
        let desc = texts.iter().find(|text| text.text == "Descending").unwrap();
        assert_eq!(asc.position.x, desc.position.x, "CHECK cannot displace one label");
        assert!((desc.position.y - asc.position.y - 24.0).abs() < 0.001);
        assert!(desc.position.x + f.text.measure("Descending", desc.font_size).0 <= leaf_panel.right() - 8.0);
        let leaf = Point::new(leaf_panel.x + 10.0, leaf_panel.y + 36.0);
        assert_eq!(f.tree.hit_test(leaf.x, leaf.y).unwrap().widget_id, f.tree.widget_id_for_node(nodes[1]).unwrap());
        pointer(&mut f, leaf, true);
        frame_size(&mut f, width, 180.0);
        pointer(&mut f, leaf, false);
        frame_size(&mut f, width, 180.0);
        assert_eq!(sinks[1].take(), Some(721));
        pointer(&mut f, leaf, false);
        assert_eq!(sinks[1].take(), None, "no release replay");
        assert!(!handles[1].borrow().is_open());
        assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert_eq!(background.get(), 0);
        let owner = f.tree.widget_id_for_node(nodes[1]).unwrap();
        f.router.request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
        key(&mut f, KeyCode::Enter, PhysicalKeyCode::Enter);
        key(&mut f, KeyCode::Down, PhysicalKeyCode::ArrowDown);
        key(&mut f, KeyCode::Right, PhysicalKeyCode::ArrowRight);
        key(&mut f, KeyCode::Right, PhysicalKeyCode::ArrowRight);
        assert_eq!(handles[1].borrow().surface().level_count(), 3);
        key(&mut f, KeyCode::Down, PhysicalKeyCode::ArrowDown);
        key(&mut f, KeyCode::Enter, PhysicalKeyCode::Enter);
        assert_eq!(sinks[1].take(), Some(721));
        assert_eq!(sinks[1].take(), None);
        assert!(!handles[1].borrow().is_open());
    }
}
fn menu_rect(frame: &RetainedSceneTestFrame, depth: u32) -> RectF {
    fn find(nodes: &[SceneNode], z: u32) -> Option<RectF> {
        for node in nodes {
            if let SceneNode::Rect(rect) = node {
                if rect.z_index == z {
                    return Some(rect.rect);
                }
            }
            let children = match node {
                SceneNode::RetainedFragment(n) => n.children.as_ref(),
                SceneNode::Clip(n) => n.children.as_slice(),
                SceneNode::Scroll(n) => n.children.as_slice(),
                SceneNode::Layer(n) => n.children.as_slice(),
                _ => continue,
            };
            if let Some(rect) = find(children, z) {
                return Some(rect);
            }
        }
        None
    }
    find(
        &frame.scene_root,
        crate::core::paint::LAYER_OVERLAY + depth * 8 + 1,
    )
    .expect("actual menu background")
}
fn motion(f: &mut BrowserInputOrderFixture, pos: Point) {
    dispatch_physical_raw(
        &mut f.app,
        &mut f.tree,
        &mut f.router,
        f.domains.primary_state_mut(),
        &mut f.fusion,
        &mut f.text,
        RawInputEvent::PointerMoved {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            position: pos,
            delta: (0.0, 0.0),
            device: PointerDevice::Mouse,
        },
    );
}
fn pointer(f: &mut BrowserInputOrderFixture, pos: Point, down: bool) {
    dispatch_physical_raw(
        &mut f.app,
        &mut f.tree,
        &mut f.router,
        f.domains.primary_state_mut(),
        &mut f.fusion,
        &mut f.text,
        RawInputEvent::PointerButton {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            position: pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            state: if down {
                crate::core::event::RawButtonState::Pressed
            } else {
                crate::core::event::RawButtonState::Released
            },
        },
    );
}

#[test]
fn dropdown_menu_app_cascade_pointer_geometry_sibling_replacement_disarm_and_retirement() {
    let (mut f, nodes, handles, sinks, background) =
        fixture(UiInteractionPolicy::NavigationAndCapture, false);
    install_cascade(&mut f, nodes[0]);
    let trigger = point(&f, nodes[0]);
    click(&mut f, trigger);
    let root = menu_rect(&frame(&mut f), 0);
    let first = Point::new(root.x + 10.0, root.y + 12.0);
    motion(&mut f, first);
    let child = menu_rect(&frame(&mut f), 1);
    assert_eq!(handles[0].borrow().surface().level_count(), 2);
    assert!(child.right() <= 320.0 && child.bottom() <= 180.0);
    assert_eq!(sinks[0].get(), None, "branch hover never emits");
    let leaf = Point::new(child.x + 10.0, child.y + 12.0);
    assert_eq!(
        f.tree.hit_test(leaf.x, leaf.y).unwrap().widget_id,
        f.tree.widget_id_for_node(nodes[0]).unwrap()
    );
    pointer(&mut f, leaf, true);
    frame(&mut f);
    motion(&mut f, Point::new(319.0, 179.0));
    frame(&mut f);
    motion(&mut f, leaf);
    frame(&mut f);
    pointer(&mut f, leaf, false);
    frame(&mut f);
    assert_eq!(
        sinks[0].get(),
        None,
        "first exit permanently disarms that press"
    );
    let direction = Point::new(root.x + 10.0, root.y + 36.0);
    motion(&mut f, direction);
    let second = menu_rect(&frame(&mut f), 1);
    assert_eq!(handles[0].borrow().surface().parent_index(1), Some(1));
    let selected = Point::new(second.x + 10.0, second.y + 36.0);
    click(&mut f, selected);
    assert_eq!(sinks[0].take(), Some(22));
    assert_eq!(sinks[0].take(), None);
    assert!(!handles[0].borrow().is_open());
    assert_eq!(
        f.domains.primary_state().keyboard_mode,
        KeyboardAuthorityMode::Navigation
    );
    click(&mut f, trigger);
    motion(&mut f, first);
    let child = menu_rect(&frame(&mut f), 1);
    let leaf = Point::new(child.x + 10.0, child.y + 12.0);
    pointer(&mut f, leaf, true);
    frame(&mut f);
    handles[0]
        .borrow_mut()
        .show(f.tree.get_absolute_paint_rect(nodes[0]).unwrap(), cascade());
    frame(&mut f);
    pointer(&mut f, leaf, false);
    frame(&mut f);
    assert_eq!(
        sinks[0].get(),
        None,
        "replacement session cannot inherit an armed press"
    );
    let outside = point(&f, nodes[2]);
    click(&mut f, outside);
    assert!(!handles[0].borrow().is_open());
    assert_eq!(background.get(), 0);
}

#[test]
fn dropdown_menu_app_same_session_branch_replacement_retires_armed_leaf() {
    let (mut f, nodes, handles, sinks, _) =
        fixture(UiInteractionPolicy::NavigationAndCapture, false);
    let actions = vec![
        command(100, "First", Some(vec![command(7, "Shared leaf", None, false)]), false),
        command(200, "Second", Some(vec![command(7, "Shared leaf", None, false)]), false),
    ];
    f.tree.node_mut(nodes[0]).unwrap().widget.as_any_mut()
        .downcast_mut::<DropdownMenu>().unwrap().set_actions(actions);
    let trigger = point(&f, nodes[0]);
    click(&mut f, trigger);
    let root = menu_rect(&frame(&mut f), 0);
    motion(&mut f, Point::new(root.x + 10.0, root.y + 12.0));
    let child = menu_rect(&frame(&mut f), 1);
    let old_leaf = Point::new(child.x + 10.0, child.y + 12.0);
    pointer(&mut f, old_leaf, true);
    frame(&mut f);
    let session = handles[0].borrow().surface().session();
    let revision = handles[0].borrow().surface().projection_revision();
    handles[0].borrow_mut().surface_mut().hover_at_level(0, Some(1));
    let child = menu_rect(&frame(&mut f), 1);
    assert_eq!(handles[0].borrow().surface().session(), session);
    assert_ne!(handles[0].borrow().surface().projection_revision(), revision);
    pointer(&mut f, Point::new(child.x + 10.0, child.y + 12.0), false);
    frame(&mut f);
    assert_eq!(sinks[0].get(), None, "same ID/index/depth cannot inherit an older branch press");
    assert_eq!(f.domains.primary_state().pointer_capture_manager.current_capture(crate::core::event::PointerId::MOUSE), None);
    assert!(handles[0].borrow().is_open());
    let leaf = Point::new(child.x + 10.0, child.y + 12.0);
    pointer(&mut f, leaf, true);
    frame(&mut f);
    frame(&mut f);
    pointer(&mut f, leaf, false);
    frame(&mut f);
    assert_eq!(sinks[0].take(), Some(7), "unchanged current leaf survives retained frames");
    assert_eq!(sinks[0].take(), None);
}

#[test]
fn dropdown_menu_app_cascade_branch_motion_down_up_before_next_frame() {
    let (mut f, nodes, handles, sinks, _) =
        fixture(UiInteractionPolicy::NavigationAndCapture, false);
    install_cascade(&mut f, nodes[0]);
    let trigger = point(&f, nodes[0]);
    click(&mut f, trigger);
    let root = menu_rect(&frame(&mut f), 0);
    let branch = Point::new(root.x + 10.0, root.y + 12.0);
    // One ordinary platform input burst: Motion opens the logical child,
    // then Down/Up arrives before a new Layout/Paint projection exists.
    motion(&mut f, branch);
    assert_eq!(handles[0].borrow().surface().level_count(), 2);
    pointer(&mut f, branch, true);
    assert!(
        handles[0].borrow().is_open(),
        "a still-current parent is not an outside click"
    );
    pointer(&mut f, branch, false);
    assert!(handles[0].borrow().is_open());
    assert_eq!(sinks[0].get(), None, "a branch cannot emit a command");
    let child = menu_rect(&frame(&mut f), 1);
    let leaf = Point::new(child.x + 10.0, child.y + 12.0);
    pointer(&mut f, leaf, true);
    frame(&mut f);
    pointer(&mut f, leaf, false);
    frame(&mut f);
    assert_eq!(sinks[0].take(), Some(11));
    assert_eq!(sinks[0].take(), None);
}

#[test]
fn dropdown_menu_app_cascade_keyboard_modal_escape_disabled_and_unchanged_hover() {
    let (mut f, nodes, handles, sinks, _) =
        fixture(UiInteractionPolicy::NavigationAndCapture, true);
    install_cascade(&mut f, nodes[0]);
    let owner = f.tree.widget_id_for_node(nodes[0]).unwrap();
    f.router
        .request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
    key(&mut f, KeyCode::Enter, PhysicalKeyCode::Enter);
    key(&mut f, KeyCode::Down, PhysicalKeyCode::ArrowDown);
    key(&mut f, KeyCode::Right, PhysicalKeyCode::ArrowRight);
    assert_eq!(handles[0].borrow().surface().level_count(), 2);
    assert_eq!(sinks[0].get(), None);
    key(&mut f, KeyCode::Down, PhysicalKeyCode::ArrowDown);
    assert_eq!(
        handles[0].borrow().surface().highlighted_at_level(1),
        Some(2),
        "disabled child skipped"
    );
    key(&mut f, KeyCode::Left, PhysicalKeyCode::ArrowLeft);
    assert_eq!(handles[0].borrow().surface().level_count(), 1);
    key(&mut f, KeyCode::Left, PhysicalKeyCode::ArrowLeft);
    assert_eq!(handles[0].borrow().surface().level_count(), 1);
    key(&mut f, KeyCode::Down, PhysicalKeyCode::ArrowDown);
    key(&mut f, KeyCode::Space, PhysicalKeyCode::Space);
    assert_eq!(handles[0].borrow().surface().parent_index(1), Some(1));
    key(&mut f, KeyCode::Enter, PhysicalKeyCode::Enter);
    assert_eq!(sinks[0].take(), Some(21));
    assert_eq!(sinks[0].take(), None);
    key(&mut f, KeyCode::Enter, PhysicalKeyCode::Enter);
    let root = menu_rect(&frame(&mut f), 0);
    for row in [2.0, 3.0] {
        motion(
            &mut f,
            Point::new(root.x + 10.0, root.y + row * 24.0 + 12.0),
        );
        frame(&mut f);
        assert_eq!(handles[0].borrow().surface().level_count(), 1);
        assert_eq!(sinks[0].get(), None);
    }
    let hover = Point::new(root.x + 10.0, root.y + 12.0);
    motion(&mut f, hover);
    frame(&mut f);
    let revision = handles[0].borrow().surface().projection_revision();
    let visual_revision = handles[0].borrow().surface().visual_revision();
    motion(&mut f, hover);
    assert_eq!(
        handles[0].borrow().surface().projection_revision(),
        revision
    );
    assert_eq!(
        handles[0].borrow().surface().visual_revision(),
        visual_revision
    );
    assert!(
        !f.tree.node(nodes[0]).unwrap().dirty_layout,
        "unchanged hover never changes layout"
    );
    // Ordinary handled dispatch retains its existing owner-Paint invalidation.
    // The menu does not change its projection or request idle continuation.
    let before_resize = menu_rect(&frame(&mut f), 1);
    let resized = frame_size(&mut f, 200.0, 180.0);
    let child = menu_rect(&resized, 1);
    assert!(child.x >= 0.0 && child.right() <= 200.0 && child.bottom() <= 180.0);
    assert!(
        child.x < before_resize.x,
        "actual narrow window flips the child left"
    );
    assert!(
        f.tree
            .hit_test(before_resize.right() - 2.0, before_resize.y + 12.0)
            .is_none_or(|hit| hit.widget_id != owner)
    );
    fn has_background(nodes: &[SceneNode]) -> bool {
        nodes.iter().any(|node| match node {
            SceneNode::Rect(rect) => rect.z_index == crate::core::paint::LAYER_OVERLAY + 1,
            SceneNode::RetainedFragment(n) => has_background(&n.children),
            SceneNode::Clip(n) => has_background(&n.children),
            SceneNode::Scroll(n) => has_background(&n.children),
            SceneNode::Layer(n) => has_background(&n.children),
            _ => false,
        })
    }
    let expected_band = f.tree.modal_band(owner);
    assert!(expected_band.is_some());
    assert!(
        resized
            .scene_root
            .iter()
            .any(|node| matches!(node, SceneNode::RetainedFragment(n)
        if n.modal_band == expected_band && has_background(&n.children))),
        "popup retains its actual modal owner band"
    );
    let modal = f.app.active_modal_input_root_node();
    key(&mut f, KeyCode::Escape, PhysicalKeyCode::Escape);
    assert!(!handles[0].borrow().is_open());
    assert_eq!(f.app.active_modal_input_root_node(), modal);
    assert_eq!(sinks[0].get(), None);
}

fn click(f: &mut BrowserInputOrderFixture, point: Point) {
    pointer(f, point, true);
    pointer(f, point, false);
    frame(f);
}

fn point(f: &BrowserInputOrderFixture, node: NodeId) -> Point {
    let rect = f.tree.get_absolute_paint_rect(node).unwrap();
    Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5)
}

fn key(f: &mut BrowserInputOrderFixture, logical: KeyCode, physical: PhysicalKeyCode) {
    let down = physical_raw_key(logical, physical, Modifiers::default(), false, None);
    dispatch_physical_raw(
        &mut f.app,
        &mut f.tree,
        &mut f.router,
        f.domains.primary_state_mut(),
        &mut f.fusion,
        &mut f.text,
        down,
    );
    let mut up = physical_raw_key(logical, physical, Modifiers::default(), false, None);
    if let RawInputEvent::Key { state, .. } = &mut up {
        *state = crate::core::event::KeyState::Up;
    }
    dispatch_physical_raw(
        &mut f.app,
        &mut f.tree,
        &mut f.router,
        f.domains.primary_state_mut(),
        &mut f.fusion,
        &mut f.text,
        up,
    );
    frame(f);
}

#[test]
fn dropdown_menu_app_capture_escape_then_other_menu_and_once_only_selection() {
    let (mut f, nodes, handles, sinks, background) =
        fixture(UiInteractionPolicy::NavigationAndCapture, false);
    let first = point(&f, nodes[0]);
    click(&mut f, first);
    assert!(handles[0].borrow().is_open());
    assert_eq!(
        f.domains.primary_state().keyboard_mode,
        KeyboardAuthorityMode::Capture
    );
    key(&mut f, KeyCode::Escape, PhysicalKeyCode::Escape);
    assert!(!handles[0].borrow().is_open());
    assert_eq!(sinks[0].get(), None);
    assert_eq!(
        f.domains.primary_state().keyboard_mode,
        KeyboardAuthorityMode::Navigation
    );
    let second = point(&f, nodes[1]);
    click(&mut f, second);
    assert!(handles[1].borrow().is_open());
    key(&mut f, KeyCode::Down, PhysicalKeyCode::ArrowDown);
    key(&mut f, KeyCode::Down, PhysicalKeyCode::ArrowDown);
    key(&mut f, KeyCode::Enter, PhysicalKeyCode::Enter);
    assert_eq!(
        sinks[1].take(),
        Some(9),
        "disabled item skipped; exactly one enabled command"
    );
    assert_eq!(sinks[1].take(), None);
    assert!(!handles[1].borrow().is_open());
    assert_eq!(background.get(), 0);
    let first = point(&f, nodes[0]);
    click(&mut f, first);
    let underlay = point(&f, nodes[2]);
    click(&mut f, underlay);
    assert!(!handles[0].borrow().is_open());
    assert_eq!(background.get(), 0, "outside dismissal cannot fall through");
}

#[test]
fn dropdown_menu_app_enter_space_disabled_pointer_policy_and_modal_precedence() {
    let (mut f, nodes, handles, sinks, _) =
        fixture(UiInteractionPolicy::NavigationAndCapture, true);
    let owner = f.tree.widget_id_for_node(nodes[0]).unwrap();
    f.router
        .request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
    for (logical, physical) in [
        (KeyCode::Enter, PhysicalKeyCode::Enter),
        (KeyCode::Space, PhysicalKeyCode::Space),
    ] {
        key(&mut f, logical, physical);
        assert!(handles[0].borrow().is_open());
        let modal = f.app.active_modal_input_root_node();
        key(&mut f, KeyCode::Escape, PhysicalKeyCode::Escape);
        assert!(!handles[0].borrow().is_open());
        assert_eq!(f.app.active_modal_input_root_node(), modal);
        assert_eq!(sinks[0].get(), None);
    }
    let p = point(&f, nodes[0]);
    click(&mut f, p);
    f.tree.request_widget_enabled(nodes[0], false).unwrap();
    crate::core::app::settle_test_widget_availability(
        &mut f.tree,
        &mut f.router,
        &mut f.fusion,
        f.domains.primary_state_mut(),
        &mut f.app.context.registry.binding_registry,
        &mut f.text,
    );
    assert!(!handles[0].borrow().is_open());
    assert_eq!(
        f.domains.primary_state().keyboard_mode,
        KeyboardAuthorityMode::Navigation
    );
    assert_eq!(sinks[0].get(), None);
    let (mut f, nodes, handles, sinks, _) = fixture(UiInteractionPolicy::PointerDriven, false);
    let owner = f.tree.widget_id_for_node(nodes[0]).unwrap();
    f.router
        .request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
    key(&mut f, KeyCode::Space, PhysicalKeyCode::Space);
    assert!(!handles[0].borrow().is_open());
    let p = point(&f, nodes[0]);
    click(&mut f, p);
    assert!(handles[0].borrow().is_open());
    key(&mut f, KeyCode::Down, PhysicalKeyCode::ArrowDown);
    key(&mut f, KeyCode::Space, PhysicalKeyCode::Space);
    assert_eq!(sinks[0].take(), Some(7));
    assert!(!handles[0].borrow().is_open());
}
