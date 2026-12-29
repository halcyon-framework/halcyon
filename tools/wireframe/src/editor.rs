//! Screen ownership, local intents, and the post-route edit checkpoint.

mod drag;
mod panels;
mod workspace;

use std::sync::mpsc::{Receiver, TryRecvError};

use halcyon::{
    model::local_commands::{LocalCommandEmitter, LocalCommandLimits},
    prelude::{LocalCommandProjection, LocalCommandWork, LocalCommands, Screen, ScreenContext, ScreenFrameContext},
};
use halcyon_wireframe::{Design, Key, Slot, WidgetKind};

use crate::{
    storage::Template,
    transport::{self, Pending},
};
use drag::{Gap, Target, Token};
use workspace::Workspace;

#[derive(Clone)]
enum Action {
    Template(Template),
    Select { key: Key, stamp: u64 },
    ChooseKind(WidgetKind),
    Destination { slot: Slot, stamp: u64 },
    Gap { target: Target },
    Add { target: Target },
    Move { source: Token, target: Target },
    Remove { source: Token },
    Clear { target: Target },
    Properties { source: Token },
    Hint { source: Token },
    Note { source: Token },
    Undo,
    Redo,
    Save,
}

enum Inbox {
    Human(Action),
    Process(Pending),
}

type Emitter = LocalCommandEmitter<Inbox>;

fn callback(sender: &Emitter, action: Action) -> impl FnMut() + 'static {
    let emitter = sender.clone();

    move || emitter.emit(Inbox::Human(action.clone()))
}

pub(crate) struct Editor {
    initial:       Option<Design>,
    stdio:         bool,
    commands:      LocalCommands<Inbox>,
    emitter:       Option<Emitter>,
    pending:       Option<Receiver<Pending>>,
    workspace:     Option<Workspace>,
    startup_error: Option<String>,
}

impl Editor {
    pub fn new(design: Design, stdio: bool) -> Self {
        // At most one process payload can be pending. Charge a conservative
        // bound for decoded values and their buffers in addition to the item.
        let payload = 8 * 1024 * 1024;
        let size = std::mem::size_of::<Inbox>();
        let limits = LocalCommandLimits::new(32, payload + size, payload + 32 * (4096 + size), 16).expect("fixed Wireframe limits");
        let commands = LocalCommands::with_payload_cost(limits, |message| {
            Some(match message {
                Inbox::Process(_) => 8 * 1024 * 1024,
                Inbox::Human(_) => 4096,
            })
        });

        Self {
            initial: Some(design),
            stdio,
            commands,
            emitter: None,
            pending: None,
            workspace: None,
            startup_error: None,
        }
    }

    fn initialize(&mut self, cx: &mut ScreenFrameContext<'_>) -> Result<(), String> {
        let design = self.initial.take().ok_or("The initial design was already consumed")?;
        let root = panels::mount_root(cx).map_err(|error| error.to_string())?;
        let emitter = cx.bind_local_commands_to(&mut self.commands, &root).map_err(|error| error.to_string())?;
        let wake = cx.app.ui_waker();
        let workspace = Workspace::mount(cx.tree, root, &emitter, wake.clone(), design)?;

        if self.stdio {
            let wake = wake.ok_or("The native UI wake capability is unavailable")?;
            self.pending = Some(transport::start(wake)?);
        }
        self.workspace = Some(workspace);
        self.emitter = Some(emitter);

        Ok(())
    }

    fn offer_process(&mut self) {
        let Some(queue) = &self.pending else { return };
        match queue.try_recv() {
            Ok(message) => {
                let emitter = self.emitter.as_ref().expect("stdio starts after local binding");
                if let Err(refusal) = emitter.try_emit(Inbox::Process(message)) {
                    let message = refusal.to_string();
                    let Inbox::Process(pending) = refusal.command else { unreachable!() };
                    let (_, reply) = pending.parts();
                    reply.refuse(message);
                }
            }
            Err(TryRecvError::Disconnected) => self.pending = None,
            Err(TryRecvError::Empty) => {}
        }
    }
}

impl Screen for Editor {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        if let Err(error) = self.initialize(cx) {
            self.startup_error = Some(error);
        }
    }

    fn startup_ready(&self) -> Result<bool, String> {
        match &self.startup_error {
            Some(error) => Err(error.clone()),
            None => Ok(self.workspace.is_some()),
        }
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        if cx.tree.is_none() || self.workspace.is_none() {
            return;
        }

        self.offer_process();
        let workspace = self.workspace.as_mut().expect("checked startup");
        workspace.poll_save();

        // SPEC-HAL-319A INV-319A-SETTLE: routed activations and the native
        // producer converge at the ordinary local-command owner. A recovery
        // pass does not replay a design mutation or a file operation.
        let mut projected = false;
        let mut reply = None;
        let settlement = self.commands.settle(cx, |work, cx| {
            let Some(tree) = cx.tree.as_deref_mut() else {
                return LocalCommandProjection::Refused;
            };
            if let LocalCommandWork::Command(action) = work {
                if let Some(completed) = workspace.dispatch(tree, action) {
                    reply = Some(completed);
                }
            }
            projected = true;
            workspace.project(tree)
        });

        match settlement {
            Ok(receipt) => {
                if receipt.report.has_failures() {
                    workspace.status("A command was refused by the editor intake");
                }
            }
            Err(error) => {
                workspace.status(format!("Editor settlement refused · {error}"));
                return;
            }
        }

        if let Some(tree) = cx.tree.as_deref_mut() {
            // Save replies and intake receipts can arrive without a local edit.
            // A standalone status write never retries a refused structural pass.
            if !projected || workspace.has_status() {
                workspace.project_status(tree);
            }
        }
        if let Some((completion, result)) = reply {
            completion.complete(result);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
        time::Instant,
    };

    use halcyon::{
        core::{
            app::{AppContext, AppRoot, EngineTicker, layout_tree},
            layout::Constraints,
            math::Size,
            rect_authority::LayoutAuthorityGuard,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        prelude::{Flex, Label, NodeId, Theme, Widget, WidgetHandle, WidgetTree},
        widgets::{auxiliary_text::AuxiliaryText, screen_host::ScreenHost, scroll_area::ScrollArea, section_header::SectionHeader, text_area::TextArea},
    };
    use halcyon_wireframe::{
        Node, Placement, WidgetSpec,
        catalog::{Direction, FlexOptions, FormOptions, LabelOptions},
    };

    struct CatalogMount {
        branch:  WidgetHandle<dyn Widget>,
        control: WidgetHandle<dyn Widget>,
        content: Vec<WidgetHandle<dyn Widget>>,
    }

    struct CatalogScreen {
        editor: Editor,
        sample: Rc<RefCell<Option<CatalogMount>>>,
    }

    impl Screen for CatalogScreen {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            self.editor.mount(cx);
            assert!(self.editor.startup_ready().unwrap());
            let live = &self.editor.workspace.as_ref().unwrap().live;
            let key = Key::from("sample");
            let node = live.design().node(&key).unwrap();
            let content = node
                .slot_names()
                .into_iter()
                .filter_map(|slot| {
                    if let WidgetSpec::TabLayout(tabs) = &node.widget
                        && slot != tabs.selected
                    {
                        return None;
                    }
                    let label = &node.slots[slot][0].key;
                    Some(live.control(label).unwrap().clone())
                })
                .collect();

            *self.sample.borrow_mut() = Some(CatalogMount {
                branch: live.handle(&key).unwrap().clone(),
                control: live.control(&key).unwrap().clone(),
                content,
            });
        }
    }

    fn assert_finite_subtree(tree: &WidgetTree, branch: NodeId, case: &str) {
        let mut remaining = vec![branch];
        while let Some(node) = remaining.pop() {
            let rect = tree.get_rect(node).unwrap();
            let layout = tree.get_cached_size(node).unwrap();
            let content = tree.get_content_size(node).unwrap();
            assert!(rect.x.is_finite() && rect.y.is_finite(), "{case} node {node:?}: {rect:?}");
            assert!(
                [rect.width, rect.height, layout.width, layout.height, content.width, content.height]
                    .into_iter()
                    .all(|length| length.is_finite() && length >= 0.0),
                "{case} node {node:?}: {rect:?}, layout {layout:?}, content {content:?}"
            );
            remaining.extend(tree.children(node));
        }
    }

    fn assert_titled_shell_layout(tree: &WidgetTree, shell: NodeId, label: NodeId, described: bool, case: &str) {
        let body = tree.parent(label).unwrap();
        let outer = tree.parent(body).unwrap();
        assert_eq!(tree.children(shell), [outer], "{case} shell children");
        let children = tree.children(outer);
        assert_eq!(children.len(), if described { 3 } else { 2 }, "{case} outer stack children");
        assert_eq!(children.last(), Some(&body), "{case} editable body");
        assert!(tree.node(children[0]).unwrap().widget().as_any().is::<SectionHeader>(), "{case} heading");
        if described {
            assert!(tree.node(children[1]).unwrap().widget().as_any().is::<AuxiliaryText>(), "{case} description");
        }

        let outer_rect = tree.get_rect(outer).unwrap();
        assert!(outer_rect.width > 0.0 && outer_rect.height > 0.0, "{case} outer stack: {outer_rect:?}");
        let mut bottom = 0.0;
        for child in children {
            let rect = tree.get_rect(child).unwrap();
            assert!(rect.width > 0.0 && rect.height > 0.0, "{case} stack child {child:?}: {rect:?}");
            assert!(rect.y >= bottom, "{case} stack child {child:?} overlaps the previous child: {rect:?}");
            bottom = rect.y + rect.height;
        }
        assert!(bottom <= outer_rect.height + 0.01, "{case} stack height {} excludes content ending at {bottom}", outer_rect.height);
    }

    #[test]
    fn catalog_defaults_layout_in_scrolling_preview_rows_at_both_widths() {
        let theme = Theme::default();
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let mut ticker = EngineTicker::new(Instant::now());
        assert_eq!(WidgetKind::ALL.len(), 35);
        let mut empty_allocations = Vec::new();
        let described_form = WidgetSpec::FormSection(FormOptions {
            description: Some("Visible beneath the heading".into()),
            ..FormOptions::default()
        });
        let fixtures = WidgetKind::ALL
            .iter()
            .map(|kind| (kind.name(), kind.defaults()))
            .chain([("FormSection with description", described_form)]);

        for (name, spec) in fixtures {
            let kind = spec.kind();
            let described = matches!(&spec, WidgetSpec::FormSection(options) if options.description.is_some());
            for grow in [0.0, 1.0] {
                let mut subject = Node::new("sample", spec.clone());
                subject.flex = Some(Placement { grow, ..Placement::default() });
                let slots: Vec<_> = subject.slot_names().into_iter().map(str::to_owned).collect();
                for (index, slot) in slots.into_iter().enumerate() {
                    let label = Node::new(format!("slot-{index}"), WidgetKind::Label.defaults());
                    subject = subject.with_slot(slot, vec![label]);
                }
                let row = Node::new(
                    "layout-row",
                    WidgetSpec::Flex(FlexOptions {
                        direction: Direction::Row,
                        ..FlexOptions::default()
                    }),
                )
                .with_slot(
                    "content",
                    vec![
                        subject,
                        Node::new(
                            "peer",
                            WidgetSpec::Label(LabelOptions {
                                text: "Peer".into(),
                                ..LabelOptions::default()
                            }),
                        ),
                    ],
                );
                let mut design = Design::blank();
                design.root.slots.insert("content".into(), vec![row]);
                let sample = Rc::new(RefCell::new(None));
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
                let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
                app.push_screen(Box::new(CatalogScreen {
                    editor: Editor::new(design, false),
                    sample: sample.clone(),
                }));
                app.rebuild_active_view(&mut tree);
                let sample = sample.borrow_mut().take().unwrap();
                let branch = tree.resolve_widget(&sample.branch).unwrap();
                assert_eq!(tree.get_flex(branch).grow, grow);
                let row = tree.parent(branch).unwrap();
                let design_root = tree.parent(row).unwrap();
                let preview = tree.parent(design_root).unwrap();
                let scroller = tree.parent(preview).unwrap();
                assert!(tree.node(scroller).unwrap().widget().as_any().is::<ScrollArea>());

                for viewport in [Size::new(1280.0, 800.0), Size::new(900.0, 640.0)] {
                    let case = format!("{name} grow {grow} at {viewport:?}");
                    ticker.begin_frame();
                    let _layout = LayoutAuthorityGuard::enter();
                    layout_tree(&mut tree, root, Constraints::loose(viewport), &theme, &mut text, None);

                    assert_finite_subtree(&tree, scroller, &case);
                    let control = tree.resolve_widget(&sample.control).unwrap();
                    let rect = tree.get_rect(control).unwrap();
                    // A horizontal divider has no intrinsic length on the row's main axis.
                    let needs_area = !matches!(kind, WidgetKind::FixedSpacer | WidgetKind::FlexSpacer) && (kind != WidgetKind::Divider || grow > 0.0);
                    if needs_area && (rect.width == 0.0 || rect.height == 0.0) {
                        empty_allocations.push(format!("{case} control: {rect:?}"));
                    }
                    if kind == WidgetKind::TimePicker && grow > 0.0 {
                        assert!(
                            tree.get_rect(branch).unwrap().width > rect.width,
                            "{case} should grow the branch while keeping the picker at its natural width"
                        );
                    }
                    for handle in &sample.content {
                        let rect = tree.get_rect(tree.resolve_widget(handle).unwrap()).unwrap();
                        if rect.width == 0.0 || rect.height == 0.0 {
                            empty_allocations.push(format!("{case} visible content: {rect:?}"));
                        }
                    }
                    if matches!(kind, WidgetKind::FormSection | WidgetKind::WindowRegion | WidgetKind::Card) {
                        let label = tree.resolve_widget(&sample.content[0]).unwrap();
                        assert_titled_shell_layout(&tree, control, label, described, &case);
                    }
                }
            }
        }
        assert!(empty_allocations.is_empty(), "{}", empty_allocations.join("\n"));
    }

    #[test]
    fn workspace_scroll_extents_stay_finite_on_mount_and_resize() {
        let theme = Theme::default();
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let mut ticker = EngineTicker::new(Instant::now());
        let authored_row = Design::from_json(
            br#"{
              "version": 1,
              "root": {"key": "root", "widget": {"kind": "Flex", "properties": {}}, "slots": {"content": [
                {"key": "row", "widget": {"kind": "Flex", "properties": {"direction": "row"}}, "slots": {"content": [
                  {"key": "message", "flex": {"grow": 1}, "widget": {"kind": "TextArea", "properties": {"initial": "Editable note"}}},
                  {"key": "scroll", "flex": {"grow": 1}, "widget": {"kind": "ScrollArea", "properties": {}}, "slots": {"content": [
                    {"key": "label", "widget": {"kind": "Label", "properties": {"text": "Details"}}}
                  ]}}
                ]}}
              ]}}
            }"#,
        )
        .unwrap();
        for (name, design) in [
            ("Settings", Template::Settings.design().unwrap()),
            ("Dashboard", Template::Dashboard.design().unwrap()),
            ("Authored scrollports", authored_row),
        ] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
            let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
            app.push_screen(Box::new(Editor::new(design, false)));
            app.rebuild_active_view(&mut tree);

            for viewport in [Size::new(1280.0, 800.0), Size::new(1000.0, 640.0)] {
                ticker.begin_frame();
                let _layout = LayoutAuthorityGuard::enter();
                layout_tree(&mut tree, root, Constraints::loose(viewport), &theme, &mut text, None);
                for (id, _) in tree.iter_nodes() {
                    if let Some(size) = tree.get_content_size(id) {
                        assert!(size.width.is_finite() && size.height.is_finite(), "{name} node {id:?}: {size:?}");
                    }
                    if let Some(rect) = tree.get_rect(id) {
                        assert!(rect.width.is_finite() && rect.height.is_finite(), "{name} node {id:?}: {rect:?}");
                    }
                }
                if name == "Authored scrollports" {
                    let editor = tree
                        .iter_nodes()
                        .find_map(|(id, node)| (node.widget().as_any().downcast_ref::<TextArea>()?.text() == "Editable note").then_some(id))
                        .unwrap();
                    let label = tree
                        .iter_nodes()
                        .find_map(|(id, node)| (node.widget().as_any().downcast_ref::<Label>()?.text == "Details").then_some(id))
                        .unwrap();
                    let scroll = tree.parent(tree.parent(label).unwrap()).unwrap();
                    assert!(tree.node(scroll).unwrap().widget().as_any().is::<ScrollArea>());
                    for id in [editor, scroll] {
                        let rect = tree.get_rect(id).unwrap();
                        assert!(rect.width > 0.0 && rect.height > 0.0, "{name} node {id:?}: {rect:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn loaded_delivery_button_opens_under_app_root_and_accepts_an_edit() {
        struct Witness {
            editor:  Editor,
            mounted: Rc<RefCell<Option<(Emitter, Target)>>>,
            edited:  Rc<Cell<bool>>,
        }

        impl Screen for Witness {
            fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
                self.editor.mount(cx);
                assert!(self.editor.startup_ready().unwrap());
                let workspace = self.editor.workspace.as_ref().unwrap();
                assert_eq!(workspace.selected, Key::from("delivery"));
                assert_eq!(workspace.target.slot, Slot::content("root"));
                *self.mounted.borrow_mut() = Some((self.editor.emitter.as_ref().unwrap().clone(), workspace.target.clone()));
            }

            fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
                self.editor.flush_pending_actions(cx);
                let live = &self.editor.workspace.as_ref().unwrap().live;
                let children = live.design().children(&Slot::content("root")).unwrap();
                assert_eq!(children[0].key, Key::from("delivery"));
                assert_eq!(children[0].widget.kind(), WidgetKind::Button);
                if children.get(1).is_some_and(|node| node.widget.kind() == WidgetKind::TextField) {
                    let tree = cx.tree.as_deref().unwrap();
                    assert!(tree.resolve_widget(live.handle(&children[0].key).unwrap()).is_ok());
                    assert!(tree.resolve_widget(live.handle(&children[1].key).unwrap()).is_ok());
                    assert_eq!(live.history().undo, 1);
                    self.edited.set(true);
                }
            }
        }

        let design = Design::from_json(
            br#"{
          "version":1,"root":{"key":"root","widget":{"kind":"Flex","properties":{}},
          "slots":{"content":[{"key":"delivery","widget":{"kind":"Button","properties":{"text":"Deliver"}}}]}}
        }"#,
        )
        .unwrap();
        let mounted = Rc::new(RefCell::new(None));
        let edited = Rc::new(Cell::new(false));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let mut app = AppRoot::new(AppContext::new(Theme::default()), root);
        app.push_screen(Box::new(Witness {
            editor:  Editor::new(design, false),
            mounted: mounted.clone(),
            edited:  edited.clone(),
        }));
        app.rebuild_active_view(&mut tree);
        let (emitter, target) = mounted.borrow_mut().take().unwrap();

        emitter.try_emit(Inbox::Human(Action::Add { target })).unwrap();
        app.flush_pending_actions_all(&mut tree);
        assert!(edited.get());
    }
}
