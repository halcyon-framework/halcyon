use super::*;
use halcyon::core::app::{AppContext, AppRoot, UiThreadConfig, layout_tree, spawn_ui_thread};
use halcyon::core::event::{
    Modifiers, PointerButton, PointerDevice, RawButtonState, RawInputEvent, WindowId,
};
use halcyon::core::layout::Constraints;
use halcyon::core::math::{Point, RectF, Size};
use halcyon::core::rect_authority::LayoutAuthorityGuard;
use halcyon::core::scene::{SceneNode, SceneSwapchain};
use halcyon::core::widget_tree::NodeId;
use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;
use halcyon::widgets::screen_host::ScreenHost;
use std::cell::Cell;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

fn descendants(tree: &WidgetTree, root: NodeId) -> Vec<NodeId> {
    let mut result = vec![root];
    let mut index = 0;
    while index < result.len() {
        result.extend(tree.children(result[index]));
        index += 1;
    }
    result
}

fn workspace(tree: &WidgetTree) -> (NodeId, NodeId, NodeId, NodeId) {
    let label = descendants(tree, tree.root().unwrap())
        .into_iter()
        .find(|&node| {
            tree.node(node)
                .unwrap()
                .widget()
                .as_any()
                .downcast_ref::<Label>()
                .is_some_and(|label| label.text == "Workspace")
        })
        .unwrap();
    let header = tree.parent(label).unwrap();
    let root = tree.parent(header).unwrap();
    let children = tree.children(root);
    assert_eq!(children.len(), 2);
    assert_eq!(children[0], header);
    let content = children[1];
    let child = tree.children(content);
    assert_eq!(child.len(), 1, "one nested TODO root in the parent's frame");
    (root, header, content, child[0])
}

#[test]
fn hosted_todo_allocates_one_child_and_obeys_retention_rebuild_and_return() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    let theme = todo::todo_theme(false);
    let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
    app.push_screen(Box::new(HostedTodo::new()));
    app.rebuild_active_view(&mut tree);
    assert_eq!(app.screens.len(), 1);
    let (parent, header, content, child) = workspace(&tree);
    let parent_handle = tree.widget_handle::<Flex>(parent).unwrap();
    let child_handle = tree.widget_handle::<Flex>(child).unwrap();
    {
        let _phase = LayoutAuthorityGuard::enter();
        layout_tree(
            &mut tree,
            root,
            Constraints::tight(Size::new(1080.0, 720.0)),
            &theme,
            &mut FontManagerTextEngine::new_with_system_ui(),
            None,
        );
    }
    assert_eq!(
        tree.get_absolute_paint_rect(header),
        Some(RectF::new(0.0, 0.0, 1080.0, 44.0))
    );
    assert_eq!(
        tree.get_absolute_paint_rect(content),
        Some(RectF::new(0.0, 44.0, 1080.0, 676.0))
    );
    assert_eq!(
        tree.get_absolute_paint_rect(child),
        tree.get_absolute_paint_rect(content)
    );
    app.flush_pending_actions_all(&mut tree);
    app.rebuild_active_view(&mut tree);
    assert_eq!(workspace(&tree), (parent, header, content, child));
    assert_eq!(tree.resolve_widget(&parent_handle), Ok(parent));
    assert_eq!(tree.resolve_widget(&child_handle), Ok(child));

    app.screens.current_mut().unwrap().mark_rebuild();
    app.rebuild_active_view(&mut tree);
    assert!(tree.resolve_widget(&parent_handle).is_err());
    assert!(tree.resolve_widget(&child_handle).is_err());
    let next = workspace(&tree);
    let next_parent = tree.widget_handle::<Flex>(next.0).unwrap();
    let next_child = tree.widget_handle::<Flex>(next.3).unwrap();

    struct Away;
    impl Screen for Away {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            cx.mount_child(Box::new(Label::new("Away")));
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    app.push_screen(Box::new(Away));
    app.rebuild_active_view(&mut tree);
    assert!(tree.resolve_widget(&next_parent).is_err());
    assert!(tree.resolve_widget(&next_child).is_err());
    app.pop_screen();
    app.rebuild_active_view(&mut tree);
    assert_eq!(app.screens.len(), 1);
    let returned = workspace(&tree);
    assert!(tree.widget_handle::<Flex>(returned.0).is_ok());
    assert!(tree.widget_handle::<Flex>(returned.3).is_ok());
    assert!(tree.resolve_widget(&next_parent).is_err());
}

#[derive(Clone, Debug)]
struct Caption {
    text: String,
    position: Point,
    size: f32,
}

#[derive(Clone, Debug)]
struct Published {
    id: u64,
    built: Instant,
    captions: Vec<Caption>,
}

fn texts(nodes: &[SceneNode], offset: Point, result: &mut Vec<Caption>) {
    for node in nodes {
        match node {
            SceneNode::Text(text) => result.push(Caption {
                text: text.text.clone(),
                position: Point::new(text.position.x + offset.x, text.position.y + offset.y),
                size: text.font_size,
            }),
            SceneNode::Clip(node) => texts(&node.children, offset, result),
            SceneNode::Layer(node) => texts(&node.children, offset, result),
            SceneNode::RetainedFragment(node) => texts(&node.children, offset, result),
            SceneNode::Scroll(node) => texts(
                &node.children,
                Point::new(offset.x - node.offset.0, offset.y - node.offset.1),
                result,
            ),
            _ => {}
        }
    }
}

impl Published {
    fn has(&self, text: &str) -> bool {
        self.captions.iter().any(|c| c.text == text)
    }

    fn caption(&self, text: &str) -> &Caption {
        self.captions
            .iter()
            .find(|c| c.text == text)
            .unwrap_or_else(|| panic!("missing {text}: {self:?}"))
    }

    fn target(caption: &Caption) -> Point {
        Point::new(
            caption.position.x + caption.size * 0.5,
            caption.position.y + caption.size * 0.5,
        )
    }

    fn at(&self, text: &str) -> Point {
        Self::target(self.caption(text))
    }

    fn field(&self, label: &str) -> Option<&Caption> {
        let label = self.captions.iter().find(|c| c.text == label)?;
        self.captions
            .iter()
            .filter(|c| {
                c.position.y > label.position.y + label.size
                    && c.position.y < label.position.y + label.size * 4.0
                    && c.position.x >= label.position.x
                    && c.position.x < label.position.x + label.size
            })
            .min_by(|a, b| a.position.y.total_cmp(&b.position.y))
    }

    fn row(&self, title: &str) -> Option<&Caption> {
        let task = self.captions.iter().find(|c| c.text == "Task")?;
        let priority = self
            .captions
            .iter()
            .find(|c| c.text == "Priority" && (c.position.y - task.position.y).abs() < task.size)?;
        self.captions.iter().find(|c| {
            c.text == title
                && c.position.x >= task.position.x
                && c.position.x < priority.position.x
                && c.position.y > task.position.y + task.size
        })
    }

    fn matching(&self, n: usize) -> bool {
        self.has(&format!(
            "{n} matching {}",
            if n == 1 { "task" } else { "tasks" }
        ))
    }

    fn selected(&self, n: usize) -> bool {
        let prefix = format!("{n} {} selected", if n == 1 { "task" } else { "tasks" });
        self.captions
            .iter()
            .any(|c| c.text == prefix || c.text.starts_with(&(prefix.clone() + " ·")))
    }

    fn total(&self) -> Option<usize> {
        let total = self.captions.iter().find(|c| c.text == "Total")?;
        self.captions
            .iter()
            .filter(|c| {
                c.position.x > total.position.x
                    && (c.position.y - total.position.y).abs() < total.size
            })
            .filter_map(|c| c.text.parse().ok().map(|n| (c.position.x, n)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, n)| n)
    }

    fn new_task_modal(&self) -> bool {
        self.has("Task name") && self.has("Create")
    }
}

/// A post-enqueue watermark, independent of simulated event timestamps.
#[derive(Clone, Copy)]
struct InputCut {
    enqueued: Instant,
    prior_frame: u64,
}

#[test]
fn hosted_todo_parent_actions_edit_create_cancel_and_confirm_delete_on_the_ui_worker() {
    let scenes = SceneSwapchain::new();
    let (input, events) = mpsc::channel();
    let mut config = UiThreadConfig::new(
        todo::todo_theme(false),
        Box::new(FontManagerTextEngine::new_with_system_ui()),
        Constraints::tight(Size::new(1080.0, 720.0)),
    );
    // This is the actual registered provider. No observer Screen or extra hooks.
    config.initial_screen = Some(Box::new(|| Box::new(HostedTodo::new())));
    let worker = spawn_ui_thread(
        config,
        || {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
            (tree, root)
        },
        events,
        Arc::clone(&scenes),
    );

    let cut = Cell::new(None::<InputCut>);
    let wait = |label: &str, check: &dyn Fn(&Published) -> bool| {
        let end = Instant::now() + Duration::from_secs(8);
        let mut first_after_enqueue = None;
        let mut last = None;
        loop {
            if let Some(frame) = scenes.latest() {
                let fresh = if let Some(cut) = cut.get() {
                    if frame.frame_id > cut.prior_frame && frame.build_time > cut.enqueued {
                        // A second published traversal rules out a frame whose
                        // raw-input drain preceded the post-enqueue watermark. Wait for
                        // production output only; do not inject observation input.
                        let first = first_after_enqueue.get_or_insert(frame.frame_id);
                        frame.frame_id > *first
                    } else {
                        false
                    }
                } else {
                    true
                };
                if fresh
                    && last
                        .as_ref()
                        .is_none_or(|s: &Published| s.id != frame.frame_id)
                {
                    let mut captions = Vec::new();
                    texts(&frame.scene.root, Point::zero(), &mut captions);
                    let state = Published {
                        id: frame.frame_id,
                        built: frame.build_time,
                        captions,
                    };
                    if check(&state) {
                        println!(
                            "host publication {label}: frame={} built={:?} matching={:?} total={:?}",
                            state.id,
                            state.built,
                            state
                                .captions
                                .iter()
                                .find(|c| c.text.contains("matching task"))
                                .map(|c| &c.text),
                            state.total()
                        );
                        break state;
                    }
                    last = Some(state);
                }
            }
            assert!(
                Instant::now() < end,
                "{label}: no qualifying published result; last={last:?}"
            );
            std::thread::yield_now();
        }
    };
    let clock = Cell::new(Instant::now() - Duration::from_secs(60));
    let pointer = Cell::new(Point::new(10.0, 10.0));
    let send = |events: Vec<RawInputEvent>, time, position| {
        for event in events {
            input.send(event).unwrap();
        }
        cut.set(Some(InputCut {
            enqueued: Instant::now(),
            prior_frame: scenes.latest().map_or(0, |f| f.frame_id),
        }));
        clock.set(time);
        pointer.set(position);
    };
    let press = |time, position, state| RawInputEvent::PointerButton {
        window_id: WindowId::PRIMARY,
        time,
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        state,
        position,
    };
    let click = |position, double| {
        let time = clock.get() + Duration::from_millis(250);
        let mut events = Vec::new();
        for offset in if double { vec![0, 30] } else { vec![0] } {
            events.push(press(
                time + Duration::from_millis(offset),
                position,
                RawButtonState::Pressed,
            ));
            events.push(press(
                time + Duration::from_millis(offset + 1),
                position,
                RawButtonState::Released,
            ));
        }
        send(
            events,
            time + Duration::from_millis(if double { 31 } else { 1 }),
            position,
        );
    };
    let text = |value: &str| {
        let time = clock.get() + Duration::from_millis(250);
        send(
            vec![RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time,
                text: value.into(),
                modifiers: Modifiers::default(),
            }],
            time,
            pointer.get(),
        );
    };
    let replace = |position, value| {
        click(position, false);
        let time = clock.get() + Duration::from_millis(250);
        send(
            vec![RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time,
                text: "a".into(),
                modifiers: Modifiers {
                    meta: cfg!(target_os = "macos"),
                    ctrl: !cfg!(target_os = "macos"),
                    ..Default::default()
                },
            }],
            time,
            position,
        );
        text(value);
    };

    let initial = wait("Workspace and initial table", &|s| {
        s.has("Workspace")
            && s.row("Review expenses").is_some()
            && s.matching(72)
            && s.total() == Some(72)
    });
    let search = initial.at("Search tasks");
    replace(search, "Review");
    let filtered = wait("Review table filter", &|s| {
        s.has("Review") && s.row("Review expenses").is_some() && s.matching(10)
    });
    click(
        Published::target(filtered.row("Review expenses").unwrap()),
        true,
    );
    let form = wait("actual inspector", &|s| {
        s.field("Name").is_some_and(|c| c.text == "Review expenses")
    });
    replace(
        Published::target(form.field("Name").unwrap()),
        "Review expenses hosted",
    );
    let draft = wait("owned Name draft", &|s| {
        s.field("Name")
            .is_some_and(|c| c.text == "Review expenses hosted")
            && s.row("Review expenses").is_some()
            && s.has("Apply")
    });
    click(draft.at("Apply"), false);
    let applied = wait("committed table title", &|s| {
        s.row("Review expenses hosted").is_some() && !s.has("Apply") && s.total() == Some(72)
    });
    replace(
        Published::target(applied.field("Name").unwrap()),
        "Review expenses discarded",
    );
    let discard = wait("distinct unapplied draft", &|s| {
        s.field("Name")
            .is_some_and(|c| c.text == "Review expenses discarded")
            && s.row("Review expenses hosted").is_some()
            && s.has("Cancel")
    });
    click(discard.at("Cancel"), false);
    let canceled = wait("Cancel restores the committed value", &|s| {
        s.field("Name")
            .is_some_and(|c| c.text == "Review expenses hosted")
            && s.row("Review expenses hosted").is_some()
            && !s.has("Apply")
    });

    click(canceled.at("New task"), false);
    let modal = wait(
        "New task through registered parent",
        &Published::new_task_modal,
    );
    replace(
        Published::target(modal.field("Task name").unwrap()),
        "Hosted unique task",
    );
    let named = wait("new task modal draft", &|s| {
        s.new_task_modal()
            && s.field("Task name")
                .is_some_and(|c| c.text == "Hosted unique task")
    });
    click(named.at("Create"), false);
    wait("one Create completes", &|s| {
        !s.new_task_modal() && s.total() == Some(73)
    });
    replace(search, "Hosted unique task");
    let found = wait("unique created table row", &|s| {
        s.row("Hosted unique task").is_some()
            && s.has("Hosted unique task")
            && s.matching(1)
            && s.total() == Some(73)
    });
    click(found.at("New task"), false);
    let modal = wait("second creation modal", &Published::new_task_modal);
    replace(
        Published::target(modal.field("Task name").unwrap()),
        "Never created hosted task",
    );
    let never = wait("distinct modal draft", &|s| {
        s.field("Task name")
            .is_some_and(|c| c.text == "Never created hosted task")
    });
    // Click the real base New task command while the current creation modal
    // owns input. A fall-through would open another form and lose this draft.
    click(found.at("New task"), false);
    let shielded = wait("base New task command blocked by modal", &|s| {
        s.new_task_modal()
            && s.has("Hosted unique task")
            && s.field("Task name")
                .is_some_and(|c| c.text == "Never created hosted task")
            && s.total() == Some(73)
    });
    assert_eq!(
        never.field("Task name").unwrap().text,
        shielded.field("Task name").unwrap().text
    );
    click(shielded.at("Cancel"), false);
    wait("second Create canceled without hidden task", &|s| {
        !s.new_task_modal()
            && s.row("Hosted unique task").is_some()
            && s.matching(1)
            && s.total() == Some(73)
    });
    // Search the canceled name too; no private model observation is needed.
    replace(search, "Never created hosted task");
    wait("canceled task is absent", &|s| {
        s.matching(0) && s.total() == Some(73) && s.row("Never created hosted task").is_none()
    });
    replace(search, "Hosted unique task");
    let retained = wait("created target restored", &|s| {
        s.row("Hosted unique task").is_some() && s.matching(1) && s.total() == Some(73)
    });
    click(
        Published::target(retained.row("Hosted unique task").unwrap()),
        true,
    );
    wait("created task inspector", &|s| {
        s.field("Name")
            .is_some_and(|c| c.text == "Hosted unique task")
            && s.selected(1)
    });
    replace(search, "Hidden selected task");
    wait("living selection survives Search", &|s| {
        s.matching(0)
            && s.selected(1)
            && s.total() == Some(73)
            && s.row("Hosted unique task").is_none()
    });
    replace(search, "Hosted unique task");
    let restored = wait("living selected row restored", &|s| {
        s.matching(1)
            && s.selected(1)
            && s.total() == Some(73)
            && s.row("Hosted unique task").is_some()
    });
    click(
        Published::target(restored.row("Hosted unique task").unwrap()),
        true,
    );
    let selected = wait("restored task inspector", &|s| {
        s.field("Name")
            .is_some_and(|c| c.text == "Hosted unique task")
            && s.selected(1)
    });
    click(selected.at("Actions"), false);
    let menu = wait("actual Delete menu", &|s| {
        s.has("Delete") && !s.has("Delete task?")
    });
    click(menu.at("Delete"), false);
    let confirmation = wait("actual Delete confirmation", &|s| {
        s.has("Delete task?") && s.has("Cancel")
    });
    click(confirmation.at("Cancel"), false);
    let kept = wait("Delete Cancel retains exact table target", &|s| {
        !s.has("Delete task?")
            && s.row("Hosted unique task").is_some()
            && s.matching(1)
            && s.total() == Some(73)
            && s.selected(1)
    });
    click(kept.at("Actions"), false);
    let menu = wait("second Delete menu", &|s| {
        s.has("Delete") && !s.has("Delete task?")
    });
    click(menu.at("Delete"), false);
    let confirmation = wait("second Delete confirmation", &|s| {
        s.has("Delete task?") && s.has("Cancel")
    });
    click(confirmation.at("Delete"), false);
    // Only ordinary UI-loop settlement can consume the answer and complete the
    // qualified operation. Closing the Dialog is insufficient for this predicate.
    wait("Delete Confirm removes only the target", &|s| {
        !s.has("Delete task?")
            && s.row("Hosted unique task").is_none()
            && s.has("Hosted unique task")
            && s.matching(0)
            && s.total() == Some(72)
            && s.selected(0)
    });
    replace(search, "");
    wait("full table restored", &|s| {
        s.matching(72)
            && s.total() == Some(72)
            && s.row("Review expenses hosted").is_some()
            && s.row("Hosted unique task").is_none()
    });
    drop(input);
    worker.join().unwrap();
}
