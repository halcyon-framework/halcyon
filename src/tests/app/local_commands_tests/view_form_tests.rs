use super::*;
use crate::{
    core::{
        composition::{View, ViewError, ViewFieldError, ViewNotifier, ViewOutputKind},
        rect_authority::LayoutAuthorityGuard,
    },
    widgets::progress_bar::ProgressBar,
};

fn text(tree: &WidgetTree, field: &WidgetHandle<TextField>) -> String {
    tree.read_widget(field, |field| field.text().to_owned()).unwrap()
}

fn caption(tree: &WidgetTree, label: &WidgetHandle<Label>) -> String {
    tree.read_widget(label, |label| label.text.clone()).unwrap()
}

fn enter(f: &mut Fixture) {
    for state in [KeyState::Down, KeyState::Up] {
        f.raw(RawInputEvent::Key {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            key_code: KeyCode::Enter,
            physical_key: PhysicalKeyCode::Enter,
            reservation: None,
            state,
            repeat: false,
            modifiers: Modifiers::default(),
        });
    }
}

#[test]
fn view_form_public_example_routes_edit_submit_enter_clear_and_validation() {
    let mut f = Fixture::with_screen(Box::new(view_form_example::tests::screen()), Rc::default());
    let [_, field, submit, clear, draft, sent, status] = f.tree.children(f.app.base_screen_node.unwrap()).try_into().unwrap();
    let field_handle = f.tree.widget_handle::<TextField>(field).unwrap();
    let submit = f.tree.widget_handle::<Button>(submit).unwrap();
    let clear = f.tree.widget_handle::<Button>(clear).unwrap();
    let draft = f.tree.widget_handle::<Label>(draft).unwrap();
    let sent = f.tree.widget_handle::<Label>(sent).unwrap();
    let status = f.tree.widget_handle::<Label>(status).unwrap();
    f.click_point(f.center(&field_handle));
    f.frame();
    f.text("ab");
    f.frame();
    assert_eq!(caption(&f.tree, &draft), "Draft: ab");
    assert_eq!(caption(&f.tree, &sent), "Submitted: ");
    f.click(&submit);
    f.frame();
    assert_eq!(caption(&f.tree, &sent), "Submitted: ab");

    f.click(&clear);
    f.click(&submit);
    f.frame();
    assert_eq!(caption(&f.tree, &draft), "Draft: ");
    assert_eq!(caption(&f.tree, &sent), "Submitted: ab");
    assert_eq!(caption(&f.tree, &status), "Enter a message before submitting");
    f.click_point(f.center(&field_handle));
    f.text("β repaired");
    enter(&mut f);
    f.frame();
    assert_eq!(caption(&f.tree, &sent), "Submitted: β repaired");
    assert_eq!(caption(&f.tree, &status), "Message submitted");
    assert_eq!(f.tree.resolve_widget(&field_handle), Ok(field));
    assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::Ready);
    assert!(!f.app.has_pending_local_commands());
}

#[test]
fn view_form_public_example_same_batch_edit_clear_edit_keeps_the_last_value() {
    let mut f = Fixture::with_screen(Box::new(view_form_example::tests::screen()), Rc::default());
    let nodes = f.tree.children(f.app.base_screen_node.unwrap());
    let field = f.tree.widget_handle::<TextField>(nodes[1]).unwrap();
    let clear = f.tree.widget_handle::<Button>(nodes[3]).unwrap();
    let draft = f.tree.widget_handle::<Label>(nodes[4]).unwrap();
    f.click_point(f.center(&field));
    f.frame();
    f.text("ab");
    f.click(&clear);
    f.click_point(f.center(&field));
    f.text("x");
    f.frame();
    assert_eq!(text(&f.tree, &field), "x");
    assert_eq!(caption(&f.tree, &draft), "Draft: x");
}

#[derive(Default)]
struct Probe {
    field_reads:  Cell<[usize; 2]>,
    output_reads: Cell<usize>,
    edits:        RefCell<Vec<(usize, String)>>,
    submits:      RefCell<Vec<(String, String)>>,
    clears:       Cell<usize>,
    errors:       RefCell<Vec<(usize, WidgetAccessError)>>,
    outputs:      RefCell<Vec<(usize, ViewOutputKind, WidgetAccessError)>>,
    invalid:      RefCell<Vec<LocalCommandSettleError>>,
    receipts:     Cell<usize>,
    notifier:     RefCell<Option<ViewNotifier>>,
}

// Deliberately non-Clone ordinary application state, with test observations
// separate from the actual strings consumed by the declaration sources.
struct Draft {
    first:  String,
    second: String,
    probe:  Rc<Probe>,
}

fn form(probe: Rc<Probe>) -> View<Draft> {
    let field_observer = probe.clone();
    View::form(
        Draft {
            first:  "start".into(),
            second: String::new(),
            probe:  probe.clone(),
        },
        move |view| {
            view.layout(Flex::column().with_spacing(8.0));
            view.on_field_error(|_| panic!("the last observer must replace this one"));
            let field_observer = field_observer.clone();
            view.on_field_error(move |ViewFieldError { index, cause }| field_observer.errors.borrow_mut().push((*index, cause.clone())));
            view.text_field(
                |model| {
                    let mut reads = model.probe.field_reads.get();
                    reads[0] += 1;
                    model.probe.field_reads.set(reads);
                    &model.first
                },
                |model, value| {
                    model.probe.edits.borrow_mut().push((0, value.clone()));
                    model.first = value;
                },
            )
            .on_submit(|model| model.probe.submits.borrow_mut().push((model.first.clone(), model.second.clone())));
            view.text_field(
                |model| {
                    let mut reads = model.probe.field_reads.get();
                    reads[1] += 1;
                    model.probe.field_reads.set(reads);
                    &model.second
                },
                |model, value| {
                    model.probe.edits.borrow_mut().push((1, value.clone()));
                    model.second = value;
                },
            );
            view.button("Submit")
                .on_click(|model| model.probe.submits.borrow_mut().push((model.first.clone(), model.second.clone())));
            view.button("Clear").on_click(|model| {
                model.probe.clears.set(model.probe.clears.get() + 1);
                model.first.clear();
            });
            view.label(|model| {
                model.probe.output_reads.set(model.probe.output_reads.get() + 1);
                format!("{} | {}", model.first, model.second)
            });
            view.progress(|model| model.first.len() as f32 / 10.0);
        },
    )
    .on_mount({
        let probe = probe.clone();
        move |notifier| *probe.notifier.borrow_mut() = Some(notifier)
    })
    .on_error({
        let probe = probe.clone();
        move |error| match error {
            ViewError::Output { index, kind, cause } => probe.outputs.borrow_mut().push((*index, *kind, cause.clone())),
            ViewError::Settlement(cause) => probe.invalid.borrow_mut().push(*cause),
            ViewError::TreeUnavailable => panic!("unexpected missing tree"),
            ViewError::CommandReport(_) => {}
        }
    })
    .on_command_failure(move |_, _| probe.receipts.set(probe.receipts.get() + 1))
}

struct Host {
    views:   [Rc<RefCell<View<Draft>>>; 2],
    remount: Rc<Cell<bool>>,
}

impl Screen for Host {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let (root, ()) = cx.mount(flex(Flex::column().with_spacing(12.0), ()).capture()).unwrap();
        for view in &self.views {
            view.borrow_mut().mount_under(cx, &root).unwrap();
        }
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        for view in &self.views {
            view.borrow_mut().flush_pending_actions(cx);
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        self.remount.replace(false)
    }
}

fn pair() -> (Fixture, [Rc<Probe>; 2], [Rc<RefCell<View<Draft>>>; 2], Rc<Cell<bool>>) {
    let probes = [Rc::new(Probe::default()), Rc::new(Probe::default())];
    let views = probes.each_ref().map(|probe| Rc::new(RefCell::new(form(probe.clone()))));
    let remount = Rc::new(Cell::new(false));
    let f = Fixture::with_screen(
        Box::new(Host {
            views:   views.clone(),
            remount: remount.clone(),
        }),
        Rc::default(),
    );
    (f, probes, views, remount)
}

fn roots(f: &Fixture) -> [NodeId; 2] {
    f.tree.children(f.app.base_screen_node.unwrap()).try_into().unwrap()
}

#[test]
fn view_form_two_fields_coalesce_in_order_and_leave_idle_peer_and_equal_state_quiet() {
    let (mut f, [left, right], _, _) = pair();
    let [left_root, _] = roots(&f);
    let nodes = f.tree.children(left_root);
    let first = f.tree.widget_handle::<TextField>(nodes[0]).unwrap();
    let second = f.tree.widget_handle::<TextField>(nodes[1]).unwrap();
    let submit = f.tree.widget_handle::<Button>(nodes[2]).unwrap();
    let label = f.tree.widget_handle::<Label>(nodes[4]).unwrap();
    assert_eq!(left.field_reads.get(), [1, 1]);
    f.click_point(f.center(&first));
    f.frame();
    f.text("a");
    f.text("b");
    f.click_point(f.center(&second));
    f.text("c");
    f.click(&submit);
    f.frame();
    assert_eq!(*left.edits.borrow(), [(0, "startab".into()), (1, "c".into())]);
    assert_eq!(*left.submits.borrow(), [("startab".into(), "c".into())]);
    assert_eq!(caption(&f.tree, &label), "startab | c");
    assert_eq!(left.output_reads.get(), 2, "one command pass covers both transferred values");
    assert_eq!(right.field_reads.get(), [1, 1]);
    assert_eq!(right.output_reads.get(), 1);
    assert!(right.edits.borrow().is_empty());

    f.tree.update_widget(&first, |field, _| field.select_all()).unwrap();
    let selection = f
        .tree
        .read_widget(&first, |field| (field.cursor_pos(), field.selection().anchor, field.selection().head))
        .unwrap();
    left.notifier.borrow().as_ref().unwrap().refresh().unwrap();
    f.checkpoint();
    assert_eq!(
        f.tree
            .read_widget(&first, |field| (field.cursor_pos(), field.selection().anchor, field.selection().head))
            .unwrap(),
        selection
    );
    f.paint();
    assert!(!f.tree.node(nodes[0]).unwrap().dirty_layout);
    let reads = (left.field_reads.get(), left.output_reads.get());
    for _ in 0..3 {
        f.frame();
    }
    assert_eq!((left.field_reads.get(), left.output_reads.get()), reads);
    assert_eq!(right.field_reads.get(), [1, 1]);
    assert_eq!(f.tree.resolve_widget(&first), Ok(nodes[0]));
    assert_eq!(f.tree.resolve_widget(&second), Ok(nodes[1]));
}

#[test]
fn view_form_wrong_context_preserves_pending_value_and_retirement_remount_discards_old_slots() {
    let (mut f, [left, right], views, remount) = pair();
    let left_root = roots(&f)[0];
    let first = f.tree.widget_handle::<TextField>(f.tree.children(left_root)[0]).unwrap();
    f.click_point(f.center(&first));
    f.frame();
    f.text(" pending");
    {
        let _attempt = f.app.context.local_commands.attempt();
        f.drain_input();
    }
    assert!(left.edits.borrow().is_empty());
    let mut cx = ScreenContext::new(&mut f.app.context, &mut f.app.screens, &mut f.app.modals, Some(&mut f.tree));
    views[0].borrow_mut().flush_pending_actions(&mut cx);
    assert_eq!(*left.invalid.borrow(), [LocalCommandSettleError::NoSettlementOwner]);
    assert!(left.edits.borrow().is_empty());
    f.checkpoint();
    assert_eq!(*left.edits.borrow(), [(0, "start pending".into())]);
    assert_eq!(left.output_reads.get(), 2, "a value-only transfer projects once");
    assert_eq!(right.output_reads.get(), 1);

    let old = left.notifier.borrow().as_ref().unwrap().clone();
    f.text(" retired");
    {
        let _attempt = f.app.context.local_commands.attempt();
        f.drain_input();
    }
    remount.set(true);
    f.app.rebuild_active_view(&mut f.tree);
    f.paint();
    assert_eq!(old.refresh(), Err(LocalCommandRefusal::Retired));
    assert_eq!(f.tree.resolve_widget(&first), Err(WidgetAccessError::RetiredMount));
    let fresh = f.tree.widget_handle::<TextField>(f.tree.children(roots(&f)[0])[0]).unwrap();
    assert_eq!(text(&f.tree, &fresh), "start pending");
    f.checkpoint();
    assert_eq!(left.edits.borrow().len(), 1, "retired pending values cannot enter the surviving model");
    assert_eq!(right.output_reads.get(), 2, "the peer only reconstructed when the host requested it");
}

#[test]
fn view_form_field_refusal_recovers_without_replaying_clear_or_value_transfer() {
    for value_only in [false, true] {
        let (mut f, [left, right], _, _) = pair();
        let nodes = f.tree.children(roots(&f)[0]);
        let first = f.tree.widget_handle::<TextField>(nodes[0]).unwrap();
        let second = f.tree.widget_handle::<TextField>(nodes[1]).unwrap();
        let clear = f.tree.widget_handle::<Button>(nodes[3]).unwrap();
        let label = f.tree.widget_handle::<Label>(nodes[4]).unwrap();
        f.click_point(f.center(&second));
        f.frame();
        let (leased, _, rect) = {
            let _layout = LayoutAuthorityGuard::enter();
            f.tree.take_widget(nodes[0]).unwrap()
        };
        if value_only {
            f.text("edited");
        } else {
            f.click(&clear);
        }
        // Keep the real lease through settlement, without asking Layout to
        // acquire the deliberately unavailable field a second time.
        {
            let _attempt = f.app.context.local_commands.attempt();
            f.drain_input();
            f.checkpoint();
        }
        assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::ProjectionRefused);
        assert_eq!(*left.errors.borrow(), [(0, WidgetAccessError::TemporarilyUnavailable)]);
        assert_eq!(caption(&f.tree, &label), if value_only { "start | edited" } else { " | " });
        assert_eq!(left.clears.get(), usize::from(!value_only));
        assert_eq!(left.edits.borrow().len(), usize::from(value_only));
        assert_eq!(right.output_reads.get(), 1);
        let reads = left.field_reads.get();
        f.checkpoint();
        assert_eq!(left.field_reads.get(), reads, "idle cannot retry a refused field");
        {
            let _layout = LayoutAuthorityGuard::enter();
            f.tree.restore_widget(nodes[0], leased, rect);
        }
        f.escape();
        f.frame();
        assert_eq!(f.app.local_command_input_fence(), local_commands::InputFence::Ready);
        assert_eq!(text(&f.tree, &first), if value_only { "start" } else { "" });
        assert_eq!(left.clears.get(), usize::from(!value_only));
        assert_eq!(left.edits.borrow().len(), usize::from(value_only));
        assert!(left.submits.borrow().is_empty());
        assert_eq!(left.receipts.get(), 0, "a field refusal is not a command admission failure");
        assert_eq!(f.tree.resolve_widget(&first), Ok(nodes[0]));
    }
}

#[test]
fn view_form_refresh_reconciles_external_field_bytes_without_emitting_an_edit() {
    let (mut f, [left, right], _, _) = pair();
    let nodes = f.tree.children(roots(&f)[0]);
    let field = f.tree.widget_handle::<TextField>(nodes[0]).unwrap();
    assert_eq!(f.tree.set_text_field_text(&field, "outside projection"), Ok(true));
    left.notifier.borrow().as_ref().unwrap().refresh().unwrap();
    f.checkpoint();
    assert_eq!(text(&f.tree, &field), "start");
    assert!(left.edits.borrow().is_empty());
    assert_eq!(left.field_reads.get(), [2, 2]);
    assert_eq!(right.field_reads.get(), [1, 1]);
    assert!(f.tree.node(nodes[0]).unwrap().dirty_layout);
    let progress = f.tree.widget_handle::<ProgressBar>(nodes[5]).unwrap();
    assert_eq!(f.tree.read_widget(&progress, ProgressBar::value), Ok(0.5));
}

#[test]
fn view_form_keeps_readout_indices_separate_from_field_errors() {
    let (mut f, [left, _], _, _) = pair();
    let nodes = f.tree.children(roots(&f)[0]);
    let (leased, _, rect) = {
        let _layout = LayoutAuthorityGuard::enter();
        f.tree.take_widget(nodes[4]).unwrap()
    };
    left.notifier.borrow().as_ref().unwrap().refresh().unwrap();
    f.checkpoint();
    assert_eq!(*left.outputs.borrow(), [(0, ViewOutputKind::Label, WidgetAccessError::TemporarilyUnavailable)]);
    assert!(left.errors.borrow().is_empty());
    {
        let _layout = LayoutAuthorityGuard::enter();
        f.tree.restore_widget(nodes[4], leased, rect);
    }
    let error = ViewFieldError {
        index: 1,
        cause: WidgetAccessError::TemporarilyUnavailable,
    };
    assert!(std::error::Error::source(&error).is_some());
    assert_eq!(error.index, 1);
    assert!(error.to_string().contains("view field 1"));
}

#[cfg(feature = "inspector")]
#[test]
fn view_form_inspector_distinguishes_value_only_properties_command_refusal_and_recovery() {
    use crate::core::inspector::{InspectorObservation, InspectorProperty, PropertyOutcome, Watch, WorkKind, WorkOutcome, WorkPolicy};
    let events = |watch: &Watch| std::iter::from_fn(|| watch.try_recv().ok()).collect::<Vec<_>>();
    let (mut f, [left, _], _, _) = pair();
    let nodes = f.tree.children(roots(&f)[0]);
    let first = f.tree.widget_handle::<TextField>(nodes[0]).unwrap();
    let second = f.tree.widget_handle::<TextField>(nodes[1]).unwrap();
    let clear = f.tree.widget_handle::<Button>(nodes[3]).unwrap();
    let label = f.tree.widget_handle::<Label>(nodes[4]).unwrap();
    let first_watch = f.tree.inspector().watch_values(&first).unwrap();
    let second_watch = f.tree.inspector().watch_values(&second).unwrap();
    let label_watch = f.tree.inspector().watch(&label).unwrap();
    f.tree.inspector().set_enabled(true);
    f.click_point(f.center(&second));
    f.frame();
    events(&first_watch);
    events(&second_watch);
    events(&label_watch);
    f.text("value");
    f.frame();
    let value_only = events(&second_watch);
    assert!(value_only.iter().any(|event| event.observation
        == InspectorObservation::Property {
            property: InspectorProperty::TextFieldText,
            outcome:  PropertyOutcome::Unchanged,
        }));
    assert!(value_only.iter().all(|event| event.work.is_none() && event.display.is_none()));
    let readout = events(&label_watch);
    assert!(readout.iter().any(|event| event.observation
        == InspectorObservation::Property {
            property: InspectorProperty::LabelText,
            outcome:  PropertyOutcome::Changed,
        }));
    assert!(readout.iter().all(|event| event.work.is_none()));
    events(&first_watch);
    let (leased, _, rect) = {
        let _layout = LayoutAuthorityGuard::enter();
        f.tree.take_widget(nodes[0]).unwrap()
    };
    f.click(&clear);
    {
        let _attempt = f.app.context.local_commands.attempt();
        f.drain_input();
        f.checkpoint();
    }
    let original = events(&first_watch);
    assert!(original.iter().any(|event| event.observation
        == InspectorObservation::Property {
            property: InspectorProperty::TextFieldText,
            outcome:  PropertyOutcome::Rejected,
        }));
    let work = original
        .iter()
        .find(|event| event.observation == InspectorObservation::WorkFinished(WorkOutcome::Refused))
        .unwrap()
        .work
        .unwrap();
    assert_eq!((work.kind, work.policy), (WorkKind::Command, WorkPolicy::Required));
    assert!(original.iter().all(|event| event.display.is_none()));
    events(&second_watch);
    events(&label_watch);
    f.checkpoint();
    assert!(events(&first_watch).is_empty());
    assert!(events(&second_watch).is_empty());
    {
        let _layout = LayoutAuthorityGuard::enter();
        f.tree.restore_widget(nodes[0], leased, rect);
    }
    f.escape();
    f.frame();
    let recovery = events(&first_watch);
    assert!(recovery.iter().any(|event| event.observation
        == InspectorObservation::Property {
            property: InspectorProperty::TextFieldText,
            outcome:  PropertyOutcome::Changed,
        }));
    let retry = recovery
        .iter()
        .find(|event| event.observation == InspectorObservation::WorkFinished(WorkOutcome::Complete))
        .unwrap()
        .work
        .unwrap();
    assert_eq!((retry.kind, retry.policy), (WorkKind::ProjectOnly, WorkPolicy::Required));
    assert_ne!(retry.id, work.id);
    assert_eq!(left.edits.borrow().len(), 1);
    assert_eq!(left.clears.get(), 1);
    assert!(left.submits.borrow().is_empty());
}
