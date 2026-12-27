use super::*;
use crate::{
    core::{
        composition::{build, flex, widget},
        event::{InteractionDomainState, PointerButton, PointerDevice},
        widget::{Widget, WidgetDowncast},
        widget_tree::{WidgetAccessError, WidgetHandle},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{button::Button, flex::Flex, label::Label},
};

type Log = Rc<RefCell<Vec<String>>>;

#[derive(Clone, Copy)]
enum BaseNavigation {
    Pop,
    Clear,
}

#[derive(Clone)]
struct Probe {
    name:          &'static str,
    log:           Log,
    rebuild:       Rc<Cell<bool>>,
    rebuild_calls: Rc<Cell<u32>>,
    value:         Rc<Cell<u32>>,
    pending:       Rc<Cell<u32>>,
    displayed:     Rc<Cell<Option<u32>>>,
    mounts:        Rc<RefCell<Option<(WidgetHandle<Flex>, WidgetHandle<Label>, WidgetHandle<Button>)>>>,
    navigation:    Rc<Cell<Option<BaseNavigation>>>,
    leaves:        Rc<Cell<u32>>,
}

impl Probe {
    fn new(name: &'static str, log: &Log) -> Self {
        Self {
            name,
            log: log.clone(),
            rebuild: Rc::new(Cell::new(false)),
            rebuild_calls: Rc::new(Cell::new(0)),
            value: Rc::new(Cell::new(0)),
            pending: Rc::new(Cell::new(0)),
            displayed: Rc::new(Cell::new(None)),
            mounts: Rc::new(RefCell::new(None)),
            navigation: Rc::new(Cell::new(None)),
            leaves: Rc::new(Cell::new(0)),
        }
    }

    fn record(&self, event: &str) {
        self.log.borrow_mut().push(format!("{}:{event}", self.name));
    }

    fn install(&self, cx: &mut ScreenFrameContext<'_>) {
        self.record("mount");
        let pending = self.pending.clone();
        let (root, (label, button)) = cx
            .mount(
                flex(
                    Flex::column(),
                    (
                        widget(Label::new(format!("{}:{}", self.name, self.value.get()))).capture(),
                        widget(Button::with_text(self.name).on_click(move || pending.set(pending.get() + 1))).capture(),
                    ),
                )
                .capture(),
            )
            .unwrap();
        self.displayed.set(Some(self.value.get()));
        *self.mounts.borrow_mut() = Some((root, label, button));
    }

    fn update(&self, tree: &mut WidgetTree) {
        self.record("update");
        if self.displayed.get() != Some(self.value.get()) {
            let mounts = self.mounts.borrow();
            tree.update_widget(&mounts.as_ref().unwrap().1, |label, effects| {
                label.set_text(format!("{}:{}", self.name, self.value.get()));
                effects.invalidate_layout();
            })
            .unwrap();
            self.displayed.set(Some(self.value.get()));
        }
    }

    fn flush(&self) {
        self.record("flush");
        self.value.set(self.value.get() + self.pending.replace(0));
    }

    fn label(&self) -> WidgetHandle<Label> {
        self.mounts.borrow().as_ref().unwrap().1.clone()
    }
    fn root(&self, tree: &WidgetTree) -> NodeId {
        tree.resolve_widget(&self.mounts.borrow().as_ref().unwrap().0).unwrap()
    }
}

struct MountOnly(Probe);
impl Screen for MountOnly {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.0.install(cx);
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        self.0.update(tree);
    }
    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.0.flush();
        match self.0.navigation.take() {
            Some(BaseNavigation::Pop) => cx.nav_pop_screen(),
            Some(BaseNavigation::Clear) => cx.nav_clear_screens(),
            None => {}
        }
    }
    fn on_leave(&mut self, _: &mut ScreenContext<'_>) {
        self.0.leaves.set(self.0.leaves.get() + 1);
    }
    fn take_rebuild_flag(&mut self) -> bool {
        self.0.rebuild_calls.set(self.0.rebuild_calls.get() + 1);
        self.0.rebuild.replace(false)
    }
    fn mark_rebuild(&mut self) {
        self.0.rebuild.set(true);
    }
}

struct DefaultMount(Probe);

impl Screen for DefaultMount {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.0.install(cx);
    }
}

struct LegacyOnly {
    probe:       Probe,
    placeholder: Label,
}
impl Screen for LegacyOnly {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        self.probe.record("build");
        self.probe.install(cx);
        &mut self.placeholder
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        self.probe.update(tree);
    }
}

struct RebuildingLegacy(LegacyOnly);

impl Screen for RebuildingLegacy {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        self.0.build(cx)
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        self.0.update(tree);
    }

    fn take_rebuild_flag(&mut self) -> bool {
        true
    }
}

struct Both(Probe);
impl Screen for Both {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.0.install(cx);
    }
    fn build<'a>(&'a mut self, _: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        panic!("mount override must take precedence")
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        self.0.update(tree);
    }
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

fn app() -> (AppRoot, WidgetTree, NodeId) {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    (AppRoot::new(AppContext::new(Theme::light()), root), tree, root)
}

fn captions(nodes: &[SceneNode]) -> Vec<String> {
    let mut out = Vec::new();
    for node in nodes {
        match node {
            SceneNode::Text(text) => out.push(text.text.clone()),
            SceneNode::RetainedFragment(fragment) => out.extend(captions(&fragment.children)),
            SceneNode::Clip(clip) => out.extend(captions(&clip.children)),
            SceneNode::Layer(layer) => out.extend(captions(&layer.children)),
            SceneNode::Scroll(scroll) => out.extend(captions(&scroll.children)),
            _ => {}
        }
    }
    out
}

fn click_mounted_button(app: &mut AppRoot, tree: &mut WidgetTree, text: &mut FontManagerTextEngine, button: NodeId) {
    let pos = tree.get_absolute_paint_rect(button).unwrap().center();
    let mut router = EventRouter::new();
    let mut domain = InteractionDomainState::new();
    router.sync_focus_scopes(tree, &app.modal_mounted_nodes(), &mut domain);

    for event in [
        FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 1,
        },
        FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
        },
    ] {
        router.route_input_event(tree, event, Some(app.active_input_root_node()), text, None, &mut domain, &mut app.context.registry.binding_registry);
    }
}

fn assert_retired_label(tree: &mut WidgetTree, label: &WidgetHandle<Label>) {
    assert_eq!(tree.resolve_widget(label), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.read_widget(label, |label| label.text.clone()), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.set_label_text(label, "retired"), Err(WidgetAccessError::RetiredMount));
}

#[test]
fn mount_only_and_both_overrides_use_one_actual_root_beside_existing_overlay() {
    for both in [false, true] {
        let (mut app, mut tree, root) = app();
        let overlay = tree.add_child(root, Box::new(ToastWidget::new(app.context.toast_manager.clone())), None, 200);
        let log = Rc::new(RefCell::new(Vec::new()));
        let probe = Probe::new("base", &log);
        let screen: Box<dyn Screen> = if both { Box::new(Both(probe.clone())) } else { Box::new(MountOnly(probe.clone())) };
        app.push_screen(screen);
        app.rebuild_active_view(&mut tree);
        assert_eq!(&*log.borrow(), &["base:mount", "base:update"]);
        assert_eq!(app.base_screen_node, Some(probe.root(&tree)));
        assert_ne!(app.base_screen_node, Some(overlay));
        assert_eq!(tree.children(root), vec![overlay, probe.root(&tree)]);
        let label = probe.label();
        log.borrow_mut().clear();
        app.rebuild_active_view(&mut tree);
        assert_eq!(&*log.borrow(), &["base:update"]);
        assert_eq!(tree.resolve_widget(&label), tree.resolve_widget(&probe.label()));
    }
}

#[test]
fn mount_only_keeps_the_base_and_modal_until_an_explicit_rebuild() {
    let (mut app, mut tree, _) = app();
    let log = Rc::new(RefCell::new(Vec::new()));
    let base = Probe::new("base", &log);
    let modal = Probe::new("modal", &log);
    app.push_screen(Box::new(DefaultMount(base.clone())));
    app.open_modal(Box::new(DefaultMount(modal.clone())));
    app.rebuild_active_view(&mut tree);
    let first_base = base.label();
    let first_modal = modal.label();
    let modal_root = modal.root(&tree);
    assert_eq!(&*log.borrow(), &["base:mount", "modal:mount"]);
    assert_eq!(tree.set_label_text(&first_base, "base retained"), Ok(true));
    assert_eq!(tree.set_label_text(&first_modal, "modal retained"), Ok(true));

    for _ in 0..2 {
        app.rebuild_active_view(&mut tree);
        assert_eq!(&*log.borrow(), &["base:mount", "modal:mount"]);
        assert_eq!(tree.read_widget(&first_base, |label| label.text.clone()), Ok("base retained".to_owned()));
        assert_eq!(tree.read_widget(&first_modal, |label| label.text.clone()), Ok("modal retained".to_owned()));
        assert_eq!(app.active_input_root_node(), modal_root);
    }
    assert_eq!(tree.set_label_text(&first_base, "still writable"), Ok(true));
    assert_eq!(tree.read_widget(&first_base, |label| label.text.clone()), Ok("still writable".to_owned()));

    app.screens.mark_top_rebuild();
    app.rebuild_active_view(&mut tree);
    assert_eq!(&*log.borrow(), &["base:mount", "modal:mount", "base:mount"]);
    assert_retired_label(&mut tree, &first_base);
    let replacement = base.label();
    assert_eq!(tree.set_label_text(&replacement, "replacement"), Ok(true));

    app.rebuild_active_view(&mut tree);
    assert_eq!(&*log.borrow(), &["base:mount", "modal:mount", "base:mount"]);
    assert_eq!(tree.read_widget(&replacement, |label| label.text.clone()), Ok("replacement".to_owned()));
    assert_eq!(tree.read_widget(&first_modal, |label| label.text.clone()), Ok("modal retained".to_owned()));
    assert_eq!(app.active_input_root_node(), modal_root);
}

#[test]
fn legacy_build_bridge_preserves_direct_calls_and_retains_the_root() {
    let (mut app, mut tree, root) = app();
    let log = Rc::new(RefCell::new(Vec::new()));
    let probe = Probe::new("legacy", &log);
    let mut direct = LegacyOnly {
        probe:       probe.clone(),
        placeholder: Label::new(""),
    };
    let child = tree.add_child(root, Box::new(Flex::column()), None, 0);
    {
        let mut cx = ScreenFrameContext {
            app:         &mut app.context,
            tree:        &mut tree,
            parent_node: child,
        };
        let _ = direct.build(&mut cx);
    }
    assert_eq!(&*log.borrow(), &["legacy:build", "legacy:mount"]);
    tree.remove_node(child);
    log.borrow_mut().clear();
    app.push_screen(Box::new(direct));
    let modal = Probe::new("modal", &log);
    app.open_modal(Box::new(LegacyOnly {
        probe:       modal.clone(),
        placeholder: Label::new(""),
    }));
    app.rebuild_active_view(&mut tree);
    assert_eq!(&*log.borrow(), &["legacy:build", "legacy:mount", "legacy:update", "modal:build", "modal:mount", "modal:update"]);
    log.borrow_mut().clear();
    let first = probe.label();
    let first_modal = modal.label();
    probe.value.set(3);
    modal.value.set(5);

    app.rebuild_active_view(&mut tree);
    assert_eq!(&*log.borrow(), &["legacy:update", "modal:update"]);
    assert_eq!(tree.read_widget(&first, |label| label.text.clone()), Ok("legacy:3".to_owned()));
    assert_eq!(tree.read_widget(&first_modal, |label| label.text.clone()), Ok("modal:5".to_owned()));
    assert_eq!(tree.set_label_text(&first, "still writable"), Ok(true));
}

#[test]
fn legacy_build_bridge_honors_an_explicit_always_rebuild_policy() {
    let (mut app, mut tree, _) = app();
    let log = Rc::new(RefCell::new(Vec::new()));
    let probe = Probe::new("legacy", &log);
    app.push_screen(Box::new(RebuildingLegacy(LegacyOnly {
        probe:       probe.clone(),
        placeholder: Label::new(""),
    })));
    app.rebuild_active_view(&mut tree);
    let first = probe.label();

    app.rebuild_active_view(&mut tree);
    assert_retired_label(&mut tree, &first);
    assert_eq!(tree.read_widget(&probe.label(), |label| label.text.clone()), Ok("legacy:0".to_owned()));
    assert_eq!(&*log.borrow(), &["legacy:build", "legacy:mount", "legacy:update", "legacy:build", "legacy:mount", "legacy:update",]);
}

struct Neither;
impl Screen for Neither {}

#[test]
#[should_panic(expected = "INV-SCREEN-CONSTRUCTION: implement Screen::mount or Screen::build")]
fn missing_construction_override_is_an_explicit_failure() {
    let (mut app, mut tree, _) = app();
    app.push_screen(Box::new(Neither));
    app.rebuild_active_view(&mut tree);
}

struct Roots(usize);
impl Screen for Roots {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        for _ in 0..self.0 {
            cx.mount(widget(Label::new("root"))).unwrap();
        }
    }
}

#[test]
fn insertion_delta_rejects_zero_and_multiple_base_or_modal_roots() {
    for modal in [false, true] {
        for roots in [0, 2] {
            let (mut app, mut tree, root) = app();
            let overlay = tree.add_child(root, Box::new(Label::new("existing overlay")), None, 200);
            if modal {
                app.open_modal(Box::new(Roots(roots)));
            } else {
                app.push_screen(Box::new(Roots(roots)));
            }
            let error = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.rebuild_active_view(&mut tree))).unwrap_err();
            let message = error
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| error.downcast_ref::<&str>().copied())
                .unwrap();
            assert!(message.contains(if modal { "modal[0] Screen::mount" } else { "base Screen::mount" }), "{message}");
            assert!(tree.node(overlay).is_some());
        }
    }
}

#[test]
fn retained_base_and_two_modals_update_in_order_without_granting_covered_actions() {
    let (mut app, mut tree, root) = app();
    let log = Rc::new(RefCell::new(Vec::new()));
    let base = Probe::new("base", &log);
    let lower = Probe::new("lower", &log);
    let top = Probe::new("top", &log);
    app.push_screen(Box::new(MountOnly(base.clone())));
    app.open_modal(Box::new(MountOnly(lower.clone())));
    app.open_modal(Box::new(MountOnly(top.clone())));
    app.rebuild_active_view(&mut tree);
    assert_eq!(&*log.borrow(), &["base:mount", "base:update", "lower:mount", "lower:update", "top:mount", "top:update"]);
    assert_eq!((base.rebuild_calls.get(), lower.rebuild_calls.get(), top.rebuild_calls.get()), (1, 1, 1));
    let original = [base.label(), lower.label(), top.label()];
    assert_eq!(app.active_input_root_node(), top.root(&tree));
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let mut frames = RetainedSceneTestHarness::new();
    let mut frame = |app: &AppRoot, tree: &mut WidgetTree| {
        frames.frame(tree, root, Constraints::tight(Size::new(400.0, 240.0)), &app.context.theme, &mut text, &crate::core::icons::builtin_registry())
    };
    let first = frame(&app, &mut tree);
    assert!(first.scene_built);
    assert!(!frame(&app, &mut tree).scene_built, "settled projection reuses its published scene");
    drop(frame);
    let button = tree.resolve_widget(&top.mounts.borrow().as_ref().unwrap().2).unwrap();
    click_mounted_button(&mut app, &mut tree, &mut text, button);
    log.borrow_mut().clear();
    app.flush_pending_actions_all(&mut tree);
    assert_eq!(&*log.borrow(), &["top:flush", "base:flush"]);
    assert_eq!((base.value.get(), lower.value.get(), top.value.get()), (0, 0, 1));
    base.value.set(2);
    lower.value.set(3);
    log.borrow_mut().clear();
    app.rebuild_active_view(&mut tree);
    assert_eq!(&*log.borrow(), &["base:update", "lower:update", "top:update"]);
    assert_eq!((base.rebuild_calls.get(), lower.rebuild_calls.get(), top.rebuild_calls.get()), (2, 2, 2));
    for (old, probe) in original.iter().zip([&base, &lower, &top]) {
        assert_eq!(tree.resolve_widget(old), tree.resolve_widget(&probe.label()));
    }
    let changed =
        frames.frame(&mut tree, root, Constraints::tight(Size::new(400.0, 240.0)), &app.context.theme, &mut text, &crate::core::icons::builtin_registry());
    let output = captions(&changed.scene_root);
    for expected in ["base:2", "lower:3", "top:1"] {
        assert!(output.iter().any(|text| text == expected), "{output:?}");
    }
    lower.rebuild.set(true);
    log.borrow_mut().clear();
    app.rebuild_active_view(&mut tree);
    assert_eq!(&*log.borrow(), &["base:update", "lower:mount", "lower:update", "top:update"]);
    assert_eq!((base.rebuild_calls.get(), lower.rebuild_calls.get(), top.rebuild_calls.get()), (3, 3, 3));
    assert!(!lower.rebuild.get());
    assert!(tree.resolve_widget(&original[1]).is_err());
    assert!(tree.resolve_widget(&original[0]).is_ok());
    assert!(tree.resolve_widget(&original[2]).is_ok());
    let closed = top.label();
    assert!(app.close_modal());
    log.borrow_mut().clear();
    app.rebuild_active_view(&mut tree);
    assert_eq!(&*log.borrow(), &["base:update", "lower:update"]);
    assert_eq!((base.rebuild_calls.get(), lower.rebuild_calls.get(), top.rebuild_calls.get()), (4, 4, 3));
    assert!(tree.resolve_widget(&closed).is_err());
    assert_eq!(app.active_input_root_node(), lower.root(&tree));
}

#[test]
fn inactive_screen_does_not_update_and_return_remounts_fresh_identity() {
    let (mut app, mut tree, _) = app();
    let log = Rc::new(RefCell::new(Vec::new()));
    let original = Probe::new("original", &log);
    app.push_screen(Box::new(MountOnly(original.clone())));
    app.rebuild_active_view(&mut tree);
    let retired = original.label();
    let next = Probe::new("next", &log);
    app.push_screen(Box::new(MountOnly(next.clone())));
    log.borrow_mut().clear();
    app.rebuild_active_view(&mut tree);
    assert_eq!(&*log.borrow(), &["next:mount", "next:update"]);
    assert!(tree.resolve_widget(&retired).is_err());
    original.value.set(7);
    let gone = next.label();
    app.pop_screen();
    log.borrow_mut().clear();
    app.rebuild_active_view(&mut tree);
    assert_eq!(&*log.borrow(), &["original:mount", "original:update"]);
    assert!(tree.resolve_widget(&gone).is_err());
    assert!(tree.resolve_widget(&retired).is_err());
    assert!(tree.resolve_widget(&original.label()).is_ok());
}

#[test]
fn queued_final_pop_retires_the_base_on_the_first_traversal() {
    let (mut app, mut tree, root) = app();
    let host = tree.widget_handle::<ScreenHost>(root).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    let base = Probe::new("base", &log);
    app.push_screen(Box::new(MountOnly(base.clone())));
    app.rebuild_active_view(&mut tree);
    let base_node = base.root(&tree);
    let label = base.label();

    base.navigation.set(Some(BaseNavigation::Pop));
    app.flush_pending_actions_all(&mut tree);
    assert_eq!(app.screens.len(), 1);
    app.process_nav_queue();
    assert!(app.screens.is_empty());
    assert_eq!(tree.children(root), [base_node]);
    assert_eq!(tree.read_widget(&label, |label| label.text.clone()), Ok("base:0".to_owned()));

    for _ in 0..2 {
        app.rebuild_active_view(&mut tree);
        assert_eq!(tree.resolve_widget(&host), Ok(root));
        assert!(tree.children(root).is_empty());
        assert_eq!(app.active_input_root_node(), root);
        assert_eq!(base.leaves.get(), 1);
        assert_retired_label(&mut tree, &label);
    }
}

#[test]
fn queued_final_pop_retires_logical_base_after_widget_only_replacement() {
    let (mut app, mut tree, host) = app();
    let log = Rc::new(RefCell::new(Vec::new()));
    let base = Probe::new("base", &log);
    app.push_screen(Box::new(MountOnly(base.clone())));
    app.rebuild_active_view(&mut tree);
    let root = base.root(&tree);
    let owner = tree.widget_id_for_node(root).unwrap();
    let original = tree.widget_handle::<Flex>(root).unwrap();
    let child = base.label();
    let child_node = tree.resolve_widget(&child).unwrap();

    base.navigation.set(Some(BaseNavigation::Pop));
    app.flush_pending_actions_all(&mut tree);
    app.process_nav_queue();
    assert!(app.screens.is_empty());

    tree.replace_widget_only(root, Box::new(Flex::column()));
    assert_eq!(tree.find_by_id(owner), Some(root));
    assert_eq!(tree.resolve_widget(&original), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&child), Ok(child_node));
    let replacement = tree.widget_handle::<Flex>(root).unwrap();
    assert_eq!(tree.resolve_widget(&replacement), Ok(root));

    app.rebuild_active_view(&mut tree);
    assert!(tree.children(host).is_empty());
    assert_eq!(tree.find_by_id(owner), None);
    assert_eq!(tree.resolve_widget(&replacement), Err(WidgetAccessError::RetiredMount));
    assert_retired_label(&mut tree, &child);
}

#[test]
fn queued_clear_retires_the_current_base_and_leaves_each_activation_once() {
    let (mut app, mut tree, root) = app();
    let log = Rc::new(RefCell::new(Vec::new()));
    let covered = Probe::new("covered", &log);
    let active = Probe::new("active", &log);
    app.push_screen(Box::new(MountOnly(covered.clone())));
    app.rebuild_active_view(&mut tree);
    let covered_label = covered.label();

    app.push_screen(Box::new(MountOnly(active.clone())));
    app.rebuild_active_view(&mut tree);
    let active_node = active.root(&tree);
    let active_label = active.label();
    assert_eq!((covered.leaves.get(), active.leaves.get()), (1, 0));
    assert_retired_label(&mut tree, &covered_label);

    active.navigation.set(Some(BaseNavigation::Clear));
    app.flush_pending_actions_all(&mut tree);
    assert_eq!(app.screens.len(), 2);
    app.process_nav_queue();
    assert!(app.screens.is_empty());
    assert_eq!(tree.children(root), [active_node]);

    for _ in 0..2 {
        app.rebuild_active_view(&mut tree);
        assert!(tree.children(root).is_empty());
        assert_eq!((covered.leaves.get(), active.leaves.get()), (1, 1));
        assert_retired_label(&mut tree, &covered_label);
        assert_retired_label(&mut tree, &active_label);
    }
}

#[test]
fn final_base_pop_keeps_the_retained_modal_and_its_input_route() {
    let (mut app, mut tree, root) = app();
    let log = Rc::new(RefCell::new(Vec::new()));
    let base = Probe::new("base", &log);
    let modal = Probe::new("modal", &log);
    app.push_screen(Box::new(MountOnly(base.clone())));
    app.open_modal(Box::new(MountOnly(modal.clone())));
    app.rebuild_active_view(&mut tree);
    let base_label = base.label();
    let modal_root = modal.root(&tree);
    let modal_label = modal.label();
    let modal_label_node = tree.resolve_widget(&modal_label).unwrap();
    let button = tree.resolve_widget(&modal.mounts.borrow().as_ref().unwrap().2).unwrap();

    base.navigation.set(Some(BaseNavigation::Pop));
    app.flush_pending_actions_all(&mut tree);
    app.process_nav_queue();
    assert!(app.screens.is_empty());
    app.rebuild_active_view(&mut tree);
    assert_retired_label(&mut tree, &base_label);
    assert_eq!(tree.children(root), [modal_root]);
    assert_eq!(tree.resolve_widget(&modal_label), Ok(modal_label_node));
    assert_eq!(app.active_input_root_node(), modal_root);

    let mut text = FontManagerTextEngine::new_with_system_ui();
    let mut frames = RetainedSceneTestHarness::new();
    let frame =
        frames.frame(&mut tree, root, Constraints::tight(Size::new(400.0, 240.0)), &app.context.theme, &mut text, &crate::core::icons::builtin_registry());
    assert!(frame.scene_built);
    click_mounted_button(&mut app, &mut tree, &mut text, button);
    app.flush_pending_actions_all(&mut tree);
    assert_eq!(modal.value.get(), 1);

    app.rebuild_active_view(&mut tree);
    assert_retired_label(&mut tree, &base_label);
    assert_eq!(tree.children(root), [modal_root]);
    assert_eq!(tree.resolve_widget(&modal_label), Ok(modal_label_node));
    assert_eq!(tree.read_widget(&modal_label, |label| label.text.clone()), Ok("modal:1".to_owned()));
    assert_eq!(app.active_input_root_node(), modal_root);
    assert_eq!((base.leaves.get(), modal.leaves.get()), (1, 0));
}

#[test]
fn recycled_base_slot_preserves_independent_sibling_on_final_pop_and_replacement() {
    for reveal in [false, true] {
        let (mut app, mut tree, root) = app();
        let log = Rc::new(RefCell::new(Vec::new()));
        let previous = Probe::new("previous", &log);
        let previous_label = if reveal {
            app.push_screen(Box::new(MountOnly(previous.clone())));
            app.rebuild_active_view(&mut tree);
            Some(previous.label())
        } else {
            None
        };
        let base = Probe::new("base", &log);
        app.push_screen(Box::new(MountOnly(base.clone())));
        app.rebuild_active_view(&mut tree);
        let old_root = base.root(&tree);
        let base_label = base.label();

        base.navigation.set(Some(BaseNavigation::Pop));
        app.flush_pending_actions_all(&mut tree);
        app.process_nav_queue();
        assert_eq!(app.screens.is_empty(), !reveal);

        // Retire the descendants first so the next allocation reuses the root slot.
        for child in tree.children(old_root) {
            tree.remove_node(child);
        }
        tree.remove_node(old_root);
        let sibling_node = tree.add_child(root, Box::new(Label::new("independent")), None, 200);
        assert_eq!(sibling_node, old_root);
        let sibling = tree.widget_handle::<Label>(sibling_node).unwrap();

        for _ in 0..2 {
            app.rebuild_active_view(&mut tree);
            assert_retired_label(&mut tree, &base_label);
            assert_eq!(tree.resolve_widget(&sibling), Ok(sibling_node));
            assert_eq!(tree.read_widget(&sibling, |label| label.text.clone()), Ok("independent".to_owned()));

            if let Some(retired) = previous_label.as_ref() {
                assert_retired_label(&mut tree, retired);
                assert!(tree.resolve_widget(&previous.label()).is_ok());
                assert_ne!(previous.root(&tree), sibling_node);
                assert_eq!(tree.children(root).len(), 2);
            } else {
                assert_eq!(tree.children(root), [sibling_node]);
            }
        }
        assert_eq!(tree.set_label_text(&sibling, "still attached"), Ok(true));
        assert_eq!(base.leaves.get(), 1);
    }
}

struct Nested {
    child: MountOnly,
}
impl Screen for Nested {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let parent = cx.mount_child(Box::new(Flex::column()));
        self.child.mount(&mut ScreenFrameContext {
            app:         &mut *cx.app,
            tree:        &mut *cx.tree,
            parent_node: parent,
        });
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        self.child.update(tree);
    }
    fn take_rebuild_flag(&mut self) -> bool {
        self.child.take_rebuild_flag()
    }
    fn mark_rebuild(&mut self) {
        self.child.mark_rebuild();
    }
    fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
        self.child.on_enter(cx);
    }
    fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
        self.child.on_leave(cx);
    }
    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        self.child.handle_input(event, cx)
    }
    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.child.flush_pending_actions(cx);
    }
}

#[test]
fn explicit_nested_mount_forwards_update_and_rebuild_once() {
    let (mut app, mut tree, _) = app();
    let log = Rc::new(RefCell::new(Vec::new()));
    let child = Probe::new("child", &log);
    child.rebuild.set(true);
    app.push_screen(Box::new(Nested {
        child: MountOnly(child.clone()),
    }));
    app.rebuild_active_view(&mut tree);
    let original = child.label();
    assert_eq!(child.rebuild_calls.get(), 1);
    assert!(!child.rebuild.get());
    assert!(tree.node(child.root(&tree)).unwrap().parent == app.base_screen_node);
    log.borrow_mut().clear();
    child.rebuild.set(true);
    app.rebuild_active_view(&mut tree);
    assert_eq!(&*log.borrow(), &["child:mount", "child:update"]);
    assert_eq!(child.rebuild_calls.get(), 2);
    assert!(!child.rebuild.get());
    assert!(tree.resolve_widget(&original).is_err());
    log.borrow_mut().clear();
    app.rebuild_active_view(&mut tree);
    assert_eq!(&*log.borrow(), &["child:update"]);
    assert_eq!(child.rebuild_calls.get(), 3);
    assert_eq!(app.screens.len(), 1);
    assert!(app.modals.is_empty());
}

struct Misreported(Label);
impl WidgetDowncast for Misreported {
    fn as_any(&self) -> &dyn std::any::Any {
        &self.0
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        &mut self.0
    }
}
impl Widget for Misreported {
    fn id(&self) -> crate::utils::id::WidgetInternalId {
        self.0.id()
    }
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> crate::core::layout::LayoutResult {
        self.0.layout(cx, constraints, children)
    }
    fn paint(&self, cx: &mut crate::core::widget::PaintContext, rect: RectF, children: &[NodeId]) {
        self.0.paint(cx, rect, children);
    }
}

struct HandledFailure;
impl Screen for HandledFailure {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let before = cx.tree.children(cx.parent_node);
        let mut retired = None;
        let result = cx.mount(flex(
            Flex::row(),
            build(|scope| {
                retired = Some(scope.mount(widget(Label::new("candidate child")).capture())?);
                scope.mount(widget(Misreported(Label::new("bad capture"))).capture())?;
                Ok(())
            }),
        ));
        assert!(result.is_err());
        assert_eq!(cx.tree.children(cx.parent_node), before);
        assert!(cx.tree.resolve_widget(retired.as_ref().unwrap()).is_err());
        cx.mount(widget(Label::new("declared error presentation"))).unwrap();
    }
}

#[test]
fn handled_recipe_failure_retires_only_candidate_before_declared_screen_root() {
    let (mut app, mut tree, root) = app();
    let sibling = tree.add_child(root, Box::new(Label::new("overlay")), None, 200);
    app.push_screen(Box::new(HandledFailure));
    app.rebuild_active_view(&mut tree);
    assert!(tree.node(sibling).is_some());
    assert_eq!(tree.children(root).len(), 2);
    assert_ne!(app.base_screen_node, Some(sibling));
}
