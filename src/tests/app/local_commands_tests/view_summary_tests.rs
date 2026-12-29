use super::*;
use crate::{
    core::{
        composition::{Memoized, View, ViewError},
        rect_authority::LayoutAuthorityGuard,
    },
    widgets::progress_bar::ProgressBar,
};

#[path = "../../../../examples/view_summary.rs"]
mod summary_example;

fn text(tree: &WidgetTree, label: &WidgetHandle<Label>) -> String {
    tree.read_widget(label, |label| label.text.clone()).unwrap()
}

#[test]
fn view_summary_public_example_routes_data_and_independent_presentation() {
    let mut f = Fixture::with_screen(Box::new(summary_example::tests::screen()), Rc::default());
    let [complete, toggle, caption, progress, detail] = f.tree.children(f.app.base_screen_node.unwrap()).try_into().unwrap();
    let complete = f.tree.widget_handle::<Button>(complete).unwrap();
    let toggle = f.tree.widget_handle::<Button>(toggle).unwrap();
    let caption = f.tree.widget_handle::<Label>(caption).unwrap();
    let progress = f.tree.widget_handle::<ProgressBar>(progress).unwrap();
    let detail = f.tree.widget_handle::<Label>(detail).unwrap();
    let identities = (caption.clone(), progress.clone(), detail.clone());

    f.click(&complete);
    f.frame();
    assert_eq!(text(&f.tree, &caption), "3 of 29 work units complete");
    assert_eq!(f.tree.read_widget(&progress, ProgressBar::value), Ok(3.0 / 29.0));
    f.click(&toggle);
    f.frame();
    assert_eq!(text(&f.tree, &detail), "1 of 4 jobs complete");
    assert_eq!(text(&f.tree, &caption), "3 of 29 work units complete");
    assert_eq!(f.tree.read_widget(&progress, ProgressBar::value), Ok(3.0 / 29.0));
    assert_eq!((caption, progress, detail), identities);
}

#[derive(Default)]
struct Probe {
    descriptions: Cell<usize>,
    keys:         Cell<usize>,
    computes:     Cell<usize>,
    selectors:    Cell<usize>,
    handlers:     Cell<usize>,
    details:      Cell<usize>,
    samples:      RefCell<Vec<u32>>,
    errors:       RefCell<Vec<WidgetAccessError>>,
}

struct Batch {
    completed: usize,
    details:   bool,
    probe:     Rc<Probe>,
}

fn summary_view(probe: Rc<Probe>) -> View<Batch> {
    let recipe_probe = probe.clone();
    View::new(
        Batch {
            completed: 0,
            details:   false,
            probe:     probe.clone(),
        },
        move |view| {
            let probe = &recipe_probe;
            probe.descriptions.set(probe.descriptions.get() + 1);
            view.layout(Flex::column().with_spacing(12.0));
            view.button("Complete").on_click(|batch| {
                batch.probe.handlers.set(batch.probe.handlers.get() + 1);
                batch.completed = (batch.completed + 1).min(4);
            });
            view.button("Details").on_click(|batch| {
                batch.probe.details.set(batch.probe.details.get() + 1);
                batch.details = !batch.details;
            });
            let summary = Memoized::new(
                |batch: &Batch| {
                    batch.probe.keys.set(batch.probe.keys.get() + 1);
                    batch.completed
                },
                |batch| {
                    batch.probe.computes.set(batch.probe.computes.get() + 1);
                    [3, 5, 8, 13][..batch.completed].iter().sum::<u32>()
                },
            );
            view.label(summary.map({
                let probe = probe.clone();
                move |done| {
                    probe.selectors.set(probe.selectors.get() + 1);
                    probe.samples.borrow_mut().push(*done);
                    format!("{done} of 29")
                }
            }));
            view.progress(summary.map({
                let probe = probe.clone();
                move |done| {
                    probe.selectors.set(probe.selectors.get() + 1);
                    *done as f32 / 29.0
                }
            }));
            view.label(|batch| if batch.details { "Details shown" } else { "Details hidden" });
        },
    )
    .on_error(move |error| match error {
        ViewError::Output { cause, .. } => probe.errors.borrow_mut().push(cause.clone()),
        other => panic!("unexpected View failure {other:?}"),
    })
}

struct Host {
    view:    View<Batch>,
    peer:    View<u8>,
    remount: Rc<Cell<bool>>,
}

impl Screen for Host {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let (root, ()) = cx.mount(flex(Flex::column().with_spacing(16.0), ()).capture()).unwrap();
        self.view.mount_under(cx, &root).unwrap();
        self.peer.mount_under(cx, &root).unwrap();
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.view.flush_pending_actions(cx);
        self.peer.flush_pending_actions(cx);
    }

    fn take_rebuild_flag(&mut self) -> bool {
        self.remount.replace(false)
    }
}

#[test]
fn view_summary_checked_recovery_reuses_computation_without_replaying_work() {
    let probe = Rc::new(Probe::default());
    let remount = Rc::new(Cell::new(false));
    let mut f = Fixture::with_screen(
        Box::new(Host {
            view:    summary_view(probe.clone()),
            peer:    View::new(0, |view| {
                view.button("Peer").on_click(|value| *value += 1);
                view.label(|value| *value);
            }),
            remount: remount.clone(),
        }),
        Rc::default(),
    );
    let [root, peer] = f.tree.children(f.app.base_screen_node.unwrap()).try_into().unwrap();
    let [complete, toggle, caption, progress, detail] = f.tree.children(root).try_into().unwrap();
    let complete = f.tree.widget_handle::<Button>(complete).unwrap();
    let toggle = f.tree.widget_handle::<Button>(toggle).unwrap();
    let caption_handle = f.tree.widget_handle::<Label>(caption).unwrap();
    let progress_handle = f.tree.widget_handle::<ProgressBar>(progress).unwrap();
    let detail = f.tree.widget_handle::<Label>(detail).unwrap();
    let peer = f.tree.widget_handle::<Button>(f.tree.children(peer)[0]).unwrap();
    assert_eq!((probe.keys.get(), probe.computes.get(), probe.selectors.get()), (2, 1, 2));
    f.click(&peer);
    f.frame();
    assert_eq!((probe.keys.get(), probe.computes.get(), probe.selectors.get()), (2, 1, 2));

    let (leased, _, rect) = {
        let _layout = LayoutAuthorityGuard::enter();
        f.tree.take_widget(caption).unwrap()
    };
    f.click(&complete);
    {
        let _attempt = f.app.context.local_commands.attempt();
        f.drain_input();
        f.checkpoint();
    }
    assert_eq!(probe.handlers.get(), 1);
    assert_eq!((probe.keys.get(), probe.computes.get(), probe.selectors.get()), (4, 2, 4));
    assert_eq!(f.tree.read_widget(&progress_handle, ProgressBar::value), Ok(3.0 / 29.0));
    assert_eq!(*probe.errors.borrow(), [WidgetAccessError::TemporarilyUnavailable]);
    let reads = probe.keys.get();
    f.checkpoint();
    f.checkpoint();
    assert_eq!(probe.keys.get(), reads, "no idle retry after a refused write");
    {
        let _layout = LayoutAuthorityGuard::enter();
        f.tree.restore_widget(caption, leased, rect);
    }
    f.escape();
    f.frame();
    assert_eq!(text(&f.tree, &caption_handle), "3 of 29");
    assert_eq!(probe.computes.get(), 2);
    assert_eq!(probe.handlers.get(), 1);
    assert_eq!(*probe.samples.borrow(), [0, 3, 3]);
    assert_eq!(f.tree.resolve_widget(&caption_handle), Ok(caption));
    assert_eq!(f.tree.resolve_widget(&progress_handle), Ok(progress));

    f.click(&complete);
    f.frame();
    assert_eq!(text(&f.tree, &caption_handle), "8 of 29");
    assert_eq!(probe.computes.get(), 3);
    assert_eq!(probe.handlers.get(), 2);
    f.click(&toggle);
    f.frame();
    assert_eq!(text(&f.tree, &detail), "Details shown");
    assert_eq!(probe.details.get(), 1);
    assert_eq!(probe.computes.get(), 3);
    assert_eq!(text(&f.tree, &caption_handle), "8 of 29");
    let reads = probe.keys.get();
    f.frame();
    assert_eq!(probe.keys.get(), reads);
    assert_eq!(probe.errors.borrow().len(), 1);

    remount.set(true);
    f.app.rebuild_active_view(&mut f.tree);
    f.paint();
    let [fresh, _] = f.tree.children(f.app.base_screen_node.unwrap()).try_into().unwrap();
    let fresh_caption = f.tree.widget_handle::<Label>(f.tree.children(fresh)[2]).unwrap();
    assert_ne!(fresh_caption, caption_handle);
    assert_eq!(text(&f.tree, &fresh_caption), "8 of 29");
    assert_eq!(probe.computes.get(), 4, "a new installation starts with an empty cache");
    assert_eq!(probe.handlers.get(), 2);
    assert_eq!(probe.descriptions.get(), 2);
}
