use super::*;
use crate::{
    core::{
        composition::{View, ViewBuilder, ViewError, ViewMountError, ViewNotifier, ViewOutputKind, remove_mounted_flex},
        rect_authority::LayoutAuthorityGuard,
    },
    widgets::progress_bar::ProgressBar,
};

#[path = "../../../../examples/independent_views.rs"]
mod independent;

fn label_text(tree: &WidgetTree, label: &WidgetHandle<Label>) -> String {
    tree.read_widget(label, |label| label.text.clone()).unwrap()
}

#[test]
fn view_example_routes_local_clicks_and_peer_refresh() {
    let mut f = Fixture::with_screen(Box::new(independent::IndependentViews::new()), Rc::default());
    let [publisher, readout] = f.tree.children(f.app.base_screen_node.unwrap()).try_into().unwrap();
    let [advance, published] = f.tree.children(publisher).try_into().unwrap();
    let [toggle, detail, steps, progress] = f.tree.children(readout).try_into().unwrap();
    let advance = f.tree.widget_handle::<Button>(advance).unwrap();
    let published = f.tree.widget_handle::<Label>(published).unwrap();
    let toggle = f.tree.widget_handle::<Button>(toggle).unwrap();
    let detail = f.tree.widget_handle::<Label>(detail).unwrap();
    let steps = f.tree.widget_handle::<Label>(steps).unwrap();
    let progress = f.tree.widget_handle::<ProgressBar>(progress).unwrap();
    let originals = [
        f.tree.resolve_widget(&published).unwrap(),
        f.tree.resolve_widget(&detail).unwrap(),
        f.tree.resolve_widget(&steps).unwrap(),
    ];

    assert_eq!(label_text(&f.tree, &published), "Published: 0");
    assert_eq!(label_text(&f.tree, &detail), "Completed: 0");
    assert_eq!(label_text(&f.tree, &steps), "Steps: 0 / 4");
    assert_eq!(f.tree.read_widget(&progress, ProgressBar::value), Ok(0.0));

    f.click(&advance);
    f.frame();
    if f.app.has_pending_local_commands() {
        f.frame();
    }
    assert_eq!(label_text(&f.tree, &published), "Published: 1");
    assert_eq!(label_text(&f.tree, &detail), "Completed: 1");
    assert_eq!(label_text(&f.tree, &steps), "Steps: 1 / 4");
    assert_eq!(f.tree.read_widget(&progress, ProgressBar::value), Ok(0.25));

    f.click(&toggle);
    f.frame();
    assert_eq!(label_text(&f.tree, &published), "Published: 1");
    assert_eq!(label_text(&f.tree, &detail), "Remaining: 3");
    assert_eq!(label_text(&f.tree, &steps), "Steps: 1 / 4");
    assert_eq!(f.tree.read_widget(&progress, ProgressBar::value), Ok(0.25));
    assert_eq!(
        [
            f.tree.resolve_widget(&published).unwrap(),
            f.tree.resolve_widget(&detail).unwrap(),
            f.tree.resolve_widget(&steps).unwrap()
        ],
        originals
    );
    assert!(!f.app.has_pending_local_commands());
}

#[derive(Default)]
struct ViewProbe {
    count:             Cell<u64>,
    progress:          Cell<f32>,
    description_calls: Cell<usize>,
    handler_calls:     Cell<usize>,
    samples:           RefCell<Vec<u64>>,
    notifier:          RefCell<Option<ViewNotifier>>,
    refused:           RefCell<Vec<(usize, ViewOutputKind, WidgetAccessError)>>,
    invalid:           RefCell<Vec<LocalCommandSettleError>>,
    missing_tree:      Cell<usize>,
    feedback:          RefCell<Vec<LocalCommandReport>>,
}

impl ViewProbe {
    fn notifier(&self) -> ViewNotifier {
        self.notifier.borrow().as_ref().unwrap().clone()
    }
}

fn probe_view(probe: Rc<ViewProbe>, required: bool) -> View<Rc<ViewProbe>> {
    let describe = {
        let probe = probe.clone();
        move |view: &mut ViewBuilder<Rc<ViewProbe>>| {
            probe.description_calls.set(probe.description_calls.get() + 1);
            view.layout(Flex::column().with_spacing(12.0));
            drop(view.button("Incomplete declaration"));
            view.button("Tick").on_click(|model| {
                model.handler_calls.set(model.handler_calls.get() + 1);
                model.count.set(model.count.get() + 1);
            });
            view.label(|model| {
                let value = model.count.get();
                model.samples.borrow_mut().push(value);
                if model.feedback.borrow().is_empty() {
                    format!("Count: {value}")
                } else {
                    format!("Count: {value} — Command refused")
                }
            });
            view.label(|model| format!("Mirror: {}", model.count.get()));
            view.progress(|model| model.progress.get());
        }
    };
    let view = if required { View::required(probe.clone(), describe) } else { View::new(probe.clone(), describe) };

    view.on_mount({
        let probe = probe.clone();

        move |notifier| *probe.notifier.borrow_mut() = Some(notifier)
    })
    .on_error(move |error| match error {
        ViewError::Output { index, kind, cause } => probe.refused.borrow_mut().push((*index, *kind, cause.clone())),
        ViewError::Settlement(error) => probe.invalid.borrow_mut().push(*error),
        ViewError::TreeUnavailable => probe.missing_tree.set(probe.missing_tree.get() + 1),
        ViewError::CommandReport(_) => {}
    })
    .on_command_failure(|model, report| model.feedback.borrow_mut().push(*report))
}

struct Pair {
    left:    View<Rc<ViewProbe>>,
    right:   View<Rc<ViewProbe>>,
    remount: Rc<Cell<bool>>,
}

impl Screen for Pair {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let (root, ()) = cx.mount(flex(Flex::column().with_spacing(16.0), ()).capture()).unwrap();
        self.left.mount_under(cx, &root).unwrap();
        self.right.mount_under(cx, &root).unwrap();
        assert!(matches!(self.left.mount_under(cx, &root), Err(ViewMountError::AlreadyMounted)));
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.left.flush_pending_actions(cx);
        self.right.flush_pending_actions(cx);
    }

    fn take_rebuild_flag(&mut self) -> bool {
        self.remount.replace(false)
    }
}

#[test]
fn view_effects_follow_checked_setters_with_no_idle_or_peer_work() {
    let left = Rc::new(ViewProbe::default());
    left.progress.set(2.0);
    let right = Rc::new(ViewProbe::default());
    let mut f = Fixture::with_screen(
        Box::new(Pair {
            left:    probe_view(left.clone(), false),
            right:   probe_view(right.clone(), false),
            remount: Rc::default(),
        }),
        Rc::default(),
    );
    let [left_node, _] = f.tree.children(f.app.base_screen_node.unwrap()).try_into().unwrap();
    let [_, label, mirror, progress] = f.tree.children(left_node).try_into().unwrap();
    let label_handle = f.tree.widget_handle::<Label>(label).unwrap();
    let mirror_handle = f.tree.widget_handle::<Label>(mirror).unwrap();
    let progress_handle = f.tree.widget_handle::<ProgressBar>(progress).unwrap();
    assert_eq!(left.description_calls.get(), 1);
    assert_eq!(right.description_calls.get(), 1);
    assert_eq!(*left.samples.borrow(), [0]);
    assert_eq!(*right.samples.borrow(), [0]);
    assert_eq!(f.tree.read_widget(&progress_handle, ProgressBar::value), Ok(1.0));
    f.frame();
    assert_eq!(*left.samples.borrow(), [0]);
    assert_eq!(*right.samples.borrow(), [0]);

    let notifier = left.notifier();
    left.progress.set(4.0);
    notifier.refresh().unwrap();
    f.checkpoint();
    assert_eq!(*left.samples.borrow(), [0, 0]);
    assert!(!f.tree.node(label).unwrap().dirty_layout);
    assert!(!f.tree.node(label).unwrap().dirty_paint);
    assert!(!f.tree.node(progress).unwrap().dirty_layout);
    assert!(!f.tree.node(progress).unwrap().dirty_paint);
    assert!(!f.paint().scene_built);

    left.progress.set(0.25);
    notifier.refresh().unwrap();
    f.checkpoint();
    assert_eq!(f.tree.read_widget(&progress_handle, ProgressBar::value), Ok(0.25));
    assert!(!f.tree.node(progress).unwrap().dirty_layout);
    assert!(f.tree.node(progress).unwrap().dirty_paint);
    assert!(!f.tree.node(label).unwrap().dirty_layout);
    assert!(!f.tree.node(label).unwrap().dirty_paint);
    f.paint();

    left.count.set(7);
    notifier.refresh().unwrap();
    f.checkpoint();
    assert!(f.tree.node(label).unwrap().dirty_layout);
    assert!(f.tree.node(mirror).unwrap().dirty_layout);
    assert!(!f.tree.node(progress).unwrap().dirty_layout);
    assert_eq!(label_text(&f.tree, &label_handle), "Count: 7");
    assert_eq!(label_text(&f.tree, &mirror_handle), "Mirror: 7");
    assert_eq!(*left.samples.borrow(), [0, 0, 0, 7]);
    assert_eq!(*right.samples.borrow(), [0]);
    assert_eq!(left.handler_calls.get(), 0);
    assert_eq!(right.handler_calls.get(), 0);
    assert_eq!(left.description_calls.get(), 1);
    assert_eq!(right.description_calls.get(), 1);
}

#[test]
fn view_recovers_checked_lease_refusal_before_the_next_routed_click() {
    for required in [false, true] {
        let probe = Rc::new(ViewProbe::default());
        probe.count.set(7);
        let mut f = Fixture::with_screen(Box::new(probe_view(probe.clone(), required)), Rc::default());
        let [button, label, mirror, _] = f.tree.children(f.app.base_screen_node.unwrap()).try_into().unwrap();
        let button = f.tree.widget_handle::<Button>(button).unwrap();
        let label_handle = f.tree.widget_handle::<Label>(label).unwrap();
        let mirror_handle = f.tree.widget_handle::<Label>(mirror).unwrap();

        // Keep a real checked output's identity but temporarily withhold the widget.
        let (leased, _, rect) = {
            let _layout = LayoutAuthorityGuard::enter();
            f.tree.take_widget(label).unwrap()
        };
        f.click(&button);
        {
            let _attempt = f.app.context.local_commands.attempt();
            f.drain_input();
            f.checkpoint();
        }

        assert_eq!(probe.count.get(), 8);
        assert_eq!(probe.handler_calls.get(), 1);
        assert_eq!(label_text(&f.tree, &mirror_handle), "Mirror: 8");
        assert_eq!(*probe.refused.borrow(), [(0, ViewOutputKind::Label, WidgetAccessError::TemporarilyUnavailable)]);
        assert!(probe.feedback.borrow().is_empty());
        let expected = if required {
            local_commands::InputFence::ProjectionRefused
        } else {
            local_commands::InputFence::Ready
        };
        assert_eq!(f.app.local_command_input_fence(), expected);
        assert!(!f.app.has_pending_local_commands());
        f.checkpoint();
        assert_eq!(*probe.samples.borrow(), [7, 8]);

        {
            let _layout = LayoutAuthorityGuard::enter();
            f.tree.restore_widget(label, leased, rect);
        }
        f.click(&button);
        f.frame();
        assert_eq!(probe.count.get(), 9);
        assert_eq!(probe.handler_calls.get(), 2);
        assert_eq!(*probe.samples.borrow(), [7, 8, 8, 9]);
        assert_eq!(label_text(&f.tree, &label_handle), "Count: 9");
        assert_eq!(label_text(&f.tree, &mirror_handle), "Mirror: 9");
        assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::Ready);
        assert!(probe.feedback.borrow().is_empty());
        assert_eq!(probe.description_calls.get(), 1);
    }
}

#[test]
fn view_notifiers_retire_with_their_own_roots_and_remount_fresh() {
    let left = Rc::new(ViewProbe::default());
    let right = Rc::new(ViewProbe::default());
    let remount = Rc::new(Cell::new(false));
    let mut f = Fixture::with_screen(
        Box::new(Pair {
            left:    probe_view(left.clone(), false),
            right:   probe_view(right.clone(), false),
            remount: remount.clone(),
        }),
        Rc::default(),
    );
    let [left_node, right_node] = f.tree.children(f.app.base_screen_node.unwrap()).try_into().unwrap();
    let left_root = f.tree.widget_handle::<Flex>(left_node).unwrap();
    let right_root = f.tree.widget_handle::<Flex>(right_node).unwrap();
    let original = left.notifier();
    let peer = right.notifier();
    original.refresh().unwrap();
    remove_mounted_flex(&mut f.tree, &left_root).unwrap();
    assert_eq!(original.refresh(), Err(LocalCommandRefusal::Retired));
    peer.refresh().unwrap();
    f.checkpoint();
    assert_eq!(*left.samples.borrow(), [0]);
    assert_eq!(*right.samples.borrow(), [0, 0]);
    assert_eq!(f.tree.resolve_widget(&right_root), Ok(right_node));

    left.count.set(4);
    remount.set(true);
    f.app.rebuild_active_view(&mut f.tree);
    f.paint();
    assert_eq!(*left.samples.borrow(), [0, 4]);
    assert_eq!(left.description_calls.get(), 2);
    assert_eq!(original.refresh(), Err(LocalCommandRefusal::Retired));
    assert_eq!(peer.refresh(), Err(LocalCommandRefusal::Retired));

    left.count.set(5);
    left.notifier().refresh().unwrap();
    f.checkpoint();
    assert_eq!(*left.samples.borrow(), [0, 4, 5]);
    assert_eq!(left.handler_calls.get(), 0);
    assert!(left.feedback.borrow().is_empty());
}

#[test]
fn view_failed_installation_removes_only_the_candidate() {
    struct Host {
        peer:      View<Rc<ViewProbe>>,
        candidate: View<()>,
        layout:    Rc<RefCell<Option<LayoutAuthorityGuard>>>,
    }

    impl Screen for Host {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            let (root, ()) = cx.mount(flex(Flex::column(), ()).capture()).unwrap();
            let peer = self.peer.mount_under(cx, &root).unwrap();
            let parent = cx.tree.resolve_widget(&root).unwrap();
            let before = cx.tree.children(parent);
            let result = self.candidate.mount_under(cx, &root);
            self.layout.borrow_mut().take();
            assert!(matches!(result, Err(ViewMountError::WrongPhase)));
            assert_eq!(cx.tree.children(parent), before);
            assert_eq!(cx.tree.children(parent), [cx.tree.resolve_widget(&peer).unwrap()]);
        }

        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            self.peer.flush_pending_actions(cx);
        }
    }

    let layout = Rc::new(RefCell::new(None));
    let installed = Rc::new(Cell::new(false));
    let candidate = View::new((), {
        let layout = layout.clone();

        move |view| {
            view.button("Candidate").on_click(|_| {});
            let guard = layout.clone();
            view.label(move |_| {
                // Refuse the next ordinary recipe after the actual root, binding
                // and preceding child are installed.
                *guard.borrow_mut() = Some(LayoutAuthorityGuard::enter());

                "Unreachable"
            });
        }
    })
    .on_mount({
        let installed = installed.clone();

        move |_| installed.set(true)
    });
    let peer = Rc::new(ViewProbe::default());
    let mut f = Fixture::with_screen(
        Box::new(Host {
            peer: probe_view(peer.clone(), false),
            candidate,
            layout,
        }),
        Rc::default(),
    );
    assert!(!installed.get());
    peer.notifier().refresh().unwrap();
    f.checkpoint();
    assert_eq!(*peer.samples.borrow(), [0, 0]);
}

#[test]
fn view_invalid_context_diagnoses_without_reducing_or_consuming_pending_work() {
    struct SharedView {
        view:          Rc<RefCell<View<Rc<ViewProbe>>>>,
        withhold_tree: Rc<Cell<bool>>,
    }

    impl Screen for SharedView {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            self.view.borrow_mut().mount(cx);
        }

        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            if self.withhold_tree.get() {
                let tree = cx.tree.take();
                self.view.borrow_mut().flush_pending_actions(cx);
                cx.tree = tree;
            } else {
                self.view.borrow_mut().flush_pending_actions(cx);
            }
        }
    }

    let probe = Rc::new(ViewProbe::default());
    let view = Rc::new(RefCell::new(probe_view(probe.clone(), false)));
    let withhold_tree = Rc::new(Cell::new(false));
    let mut f = Fixture::with_screen(
        Box::new(SharedView {
            view:          view.clone(),
            withhold_tree: withhold_tree.clone(),
        }),
        Rc::default(),
    );
    let parent = f.tree.widget_handle::<Flex>(f.app.base_screen_node.unwrap()).unwrap();
    let mut unattached = probe_view(Rc::new(ViewProbe::default()), false);
    let mut mount_cx = ScreenFrameContext {
        app:         &mut f.app.context,
        tree:        &mut f.tree,
        parent_node: f.root,
    };
    let before = mount_cx.tree.children(mount_cx.tree.resolve_widget(&parent).unwrap());
    assert!(matches!(unattached.mount_under(&mut mount_cx, &parent), Err(ViewMountError::Binding(LocalCommandBindError::NoOwner))));
    assert_eq!(mount_cx.tree.children(mount_cx.tree.resolve_widget(&parent).unwrap()), before);

    probe.count.set(4);
    probe.notifier().refresh().unwrap();
    let mut cx = ScreenContext::new(&mut f.app.context, &mut f.app.screens, &mut f.app.modals, Some(&mut f.tree));
    view.borrow_mut().flush_pending_actions(&mut cx);
    assert_eq!(*probe.invalid.borrow(), [LocalCommandSettleError::NoSettlementOwner]);
    assert_eq!(*probe.samples.borrow(), [0]);
    assert!(f.app.has_pending_local_commands());

    withhold_tree.set(true);
    f.checkpoint();
    assert_eq!(probe.missing_tree.get(), 1);
    assert_eq!(*probe.samples.borrow(), [0]);
    assert_eq!(probe.handler_calls.get(), 0);
    assert!(probe.feedback.borrow().is_empty());
    assert!(!f.app.has_pending_local_commands());
    withhold_tree.set(false);
    f.escape();
    f.frame();
    assert_eq!(*probe.samples.borrow(), [0, 4]);
}

fn full_queue_with_refusal(notifier: &ViewNotifier) -> usize {
    let capacity = LocalCommandLimits::default().queue_items();
    for _ in 0..capacity {
        assert_eq!(notifier.refresh(), Ok(LocalCommandAdmission::Queued));
    }
    assert_eq!(notifier.refresh(), Err(LocalCommandRefusal::ItemLimit));

    capacity
}

#[test]
fn view_examples_show_bounded_command_failures() {
    let hello_notifier = Rc::new(RefCell::new(None));
    let ordered_notifier = Rc::new(RefCell::new(None));
    let hello: Box<dyn Screen> = Box::new(hello::tests::screen_with_refresh({
        let notifier = hello_notifier.clone();

        move |mounted| *notifier.borrow_mut() = Some(mounted)
    }));
    let ordered: Box<dyn Screen> = Box::new(ordered::tests::screen_with_refresh({
        let notifier = ordered_notifier.clone();

        move |mounted| *notifier.borrow_mut() = Some(mounted)
    }));
    for (screen, notifier, expected) in [
        (hello, hello_notifier, "Clicks: 0 — Counter reported an error"),
        (ordered, ordered_notifier, "Count: 0 — Commands reported an error"),
    ] {
        let mut f = Fixture::with_screen(screen, Rc::default());
        let children = f.tree.children(f.app.base_screen_node.unwrap());
        let output = f.tree.widget_handle::<Label>(*children.last().unwrap()).unwrap();
        let mounted = notifier.borrow().as_ref().unwrap().clone();
        full_queue_with_refusal(&mounted);
        f.frame();
        assert_eq!(label_text(&f.tree, &output), expected);
    }
}

#[test]
fn view_reports_bounded_admission_once_and_projects_feedback() {
    let probe = Rc::new(ViewProbe::default());
    let mut f = Fixture::with_screen(Box::new(probe_view(probe.clone(), false)), Rc::default());
    let [_, label, _, _] = f.tree.children(f.app.base_screen_node.unwrap()).try_into().unwrap();
    let label = f.tree.widget_handle::<Label>(label).unwrap();
    let notifier = probe.notifier();
    let capacity = full_queue_with_refusal(&notifier);
    f.frame();
    assert_eq!(probe.feedback.borrow().len(), 1);
    assert_eq!(probe.feedback.borrow()[0].refused(LocalCommandRefusal::ItemLimit), LocalCommandCount::Exact(1));
    assert_eq!(label_text(&f.tree, &label), "Count: 0 — Command refused");
    assert_eq!(probe.handler_calls.get(), 0);
    for _ in 0..4 {
        f.frame();
    }
    assert!(!f.app.has_pending_local_commands());
    assert_eq!(probe.feedback.borrow().len(), 1);
    assert_eq!(probe.samples.borrow().len(), capacity + 2, "initial, admitted refreshes, and one feedback projection");
    let samples = probe.samples.borrow().len();
    f.frame();
    assert_eq!(probe.samples.borrow().len(), samples);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn view_diagnostic_reaches_stderr_and_observer_takes_precedence() {
    const CHILD: &str = "HALCYON_TEST_VIEW_DIAGNOSTIC_CHILD";
    if std::env::var_os(CHILD).is_some() {
        assert!(!tracing::enabled!(target: "halcyon::core::composition::view", tracing::Level::WARN));
        for custom_observer in [false, true] {
            let notifier = Rc::new(RefCell::new(None));
            let reads = Rc::new(Cell::new(0));
            let observed = Rc::new(Cell::new(0));
            let view = View::new((), {
                let reads = reads.clone();

                move |view| {
                    let reads = reads.clone();
                    view.label(move |_| {
                        reads.set(reads.get() + 1);

                        "Unchanged"
                    });
                }
            })
            .on_mount({
                let notifier = notifier.clone();

                move |mounted| *notifier.borrow_mut() = Some(mounted)
            });
            let view = if custom_observer {
                let observed = observed.clone();
                view.on_error(move |error| {
                    let ViewError::CommandReport(report) = error else {
                        panic!("expected the original notification report");
                    };
                    assert_eq!(report.notification_failures(), LocalCommandCount::Exact(1));
                    observed.set(observed.get() + 1);
                })
            } else {
                view
            };
            let mut f = Fixture::with_screen(Box::new(view), Rc::default());
            f.app.context.local_commands.set_notifier(Rc::new(|_| false));
            let mounted = notifier.borrow().as_ref().unwrap().clone();
            assert_eq!(mounted.refresh(), Ok(LocalCommandAdmission::QueuedNotificationUnavailable));
            f.checkpoint();
            f.checkpoint();
            assert_eq!(reads.get(), 2);
            assert_eq!(observed.get(), usize::from(custom_observer));
        }

        return;
    }

    // The test executable runs the same mounted consumer without a subscriber.
    // Capture native stderr instead of substituting a diagnostic sink.
    let owner = module_path!().split_once("::").unwrap().1;
    let name = format!("{owner}::view_diagnostic_reaches_stderr_and_observer_takes_precedence");
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &name, "--nocapture"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success() && stdout.contains("1 passed"), "{stdout}\n{stderr}");
    assert_eq!(stderr.matches("Halcyon View operation failed: view command report:").count(), 1, "{stderr}");
    assert!(stderr.contains("notification_failures: Exact(1)"), "{stderr}");
}
