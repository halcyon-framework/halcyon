use super::*;
use halcyon::{
    core::{
        app::{AppContext, ModalStack, ScreenStack, deliver_signals},
        event::WindowId,
        lifecycle::LifecycleRegistry,
        signal_bus::{SignalBus, SignalEnvelope, SignalPayload},
        theme::Theme,
        widget_tree::WidgetAccessError,
    },
    runtime::actions::{ActionAvailability, ActionRegistry},
};
use model::{Admission, AnalysisStats, DocumentId, JobId, RequestId, RequestOwner, RequestTicket, Revision, analyze};
use std::{sync::mpsc, time::Duration};

fn complete(work: &Work) -> Completion {
    Completion {
        ticket: work.ticket,
        result: Ok(analyze(&work.input)),
    }
}

fn model_with_view() -> (Model, ViewLifetime) {
    let mut model = Model::new();
    let view = model.open_view().unwrap();
    (model, view)
}

fn screen() -> AnalysisScreen {
    let shared = Rc::new(RefCell::new(Application::new()));
    let view = shared.borrow_mut().model.open_view().unwrap();
    AnalysisScreen::new(shared, view, true)
}

#[test]
fn out_of_order_previews_are_local_and_only_current_c_changes_the_view() {
    let (mut model, view) = model_with_view();
    let peer = model.open_view().unwrap();
    let a = model.preview(view).unwrap();
    let b = model.preview(view).unwrap();
    let c = model.preview(view).unwrap();
    let other = model.preview(peer).unwrap();

    assert_eq!(model.admit(complete(&c)), Admission::Accepted);
    let current = model.view(view).unwrap().preview;
    assert_eq!(model.admit(complete(&b)), Admission::Superseded);
    assert_eq!(model.admit(complete(&a)), Admission::Superseded);
    assert_eq!(model.view(view).unwrap().preview, current);
    assert_eq!(current.unwrap().ticket, c.ticket);
    assert_eq!(model.admit(complete(&other)), Admission::Accepted);
    assert_eq!(model.view(peer).unwrap().preview.unwrap().ticket, other.ticket);
    assert_eq!(model.outstanding(), 0);
}

#[test]
fn document_jobs_survive_retirement_while_old_preview_never_retargets_a_fresh_view() {
    let (mut model, primary) = model_with_view();
    let old = model.open_view().unwrap();
    let preview = model.preview(old).unwrap();
    let [a, b] = model.start_jobs().unwrap();
    assert_eq!(model.outstanding(), 3, "close occurs with real pending owner records");

    model.retire_view(old);
    let fresh = model.open_view().unwrap();
    assert_ne!(old, fresh);
    assert_eq!(model.admit(complete(&b)), Admission::Accepted);
    assert_eq!(model.admit(complete(&preview)), Admission::RetiredOwner);
    assert!(model.view(fresh).unwrap().preview.is_none());
    assert_eq!(model.admit(complete(&a)), Admission::Accepted);
    assert_eq!(model.jobs[0].last, Some(complete(&a)));
    assert_eq!(model.jobs[1].last, Some(complete(&b)));
    assert!(model.view(primary).is_some());
    assert_eq!(model.live_views(), 2);

    let next = model.start_jobs().unwrap();
    assert_ne!(next[0].ticket.owner, a.ticket.owner);
    assert_ne!(next[1].ticket.owner, b.ticket.owner);
}

#[test]
fn malformed_duplicate_canceled_failed_and_stale_results_keep_distinct_admission() {
    let (mut model, view) = model_with_view();
    let work = model.preview(view).unwrap();
    for (ticket, expected) in [
        (
            RequestTicket {
                document: DocumentId(2),
                ..work.ticket
            },
            Admission::WrongDocument,
        ),
        (
            RequestTicket {
                owner: RequestOwner::DocumentJob(JobId(9)),
                ..work.ticket
            },
            Admission::WrongOwner,
        ),
        (
            RequestTicket {
                revision: Revision(0),
                ..work.ticket
            },
            Admission::WrongRevision,
        ),
        (
            RequestTicket {
                request: RequestId(999),
                ..work.ticket
            },
            Admission::UnknownRequest,
        ),
    ] {
        assert_eq!(
            model.admit(Completion {
                ticket,
                result: complete(&work).result
            }),
            expected
        );
        assert!(model.view(view).unwrap().preview.is_none());
        assert_eq!(model.outstanding(), 1);
    }

    assert_eq!(model.admit(complete(&work)), Admission::Accepted);
    let result = model.view(view).unwrap().preview;
    assert_eq!(model.admit(complete(&work)), Admission::Duplicate);
    assert_eq!(model.view(view).unwrap().preview, result);

    let canceled = model.preview(view).unwrap();
    assert!(model.cancel_preview(view));
    assert_eq!(model.admit(complete(&canceled)), Admission::Canceled);
    let stale = model.preview(view).unwrap();
    model.edit_source("new revision".into()).unwrap();
    assert_eq!(model.admit(complete(&stale)), Admission::StaleRevision);
    let failed = model.preview(view).unwrap();
    assert_eq!(
        model.admit(Completion {
            ticket: failed.ticket,
            result: Err(AnalysisFailure::DeliveryClosed),
        }),
        Admission::Failed(AnalysisFailure::DeliveryClosed)
    );
}

#[test]
fn exact_utf8_stats_and_input_boundary_never_silently_analyze_old_or_truncated_text() {
    assert_eq!(analyze(""), AnalysisStats { bytes: 0, lines: 0, words: 0 });
    assert_eq!(analyze("a\r\nb\n"), AnalysisStats { bytes: 5, lines: 2, words: 2 });
    assert_eq!(analyze("a\rb"), AnalysisStats { bytes: 3, lines: 1, words: 2 });
    assert_eq!(analyze("é\u{2003}猫\n\n"), AnalysisStats { bytes: 10, lines: 2, words: 2 });

    let (mut model, view) = model_with_view();
    let limit = "é".repeat(model::INPUT_LIMIT / 2);
    assert!(model.edit_source(limit.clone()).unwrap());
    let revision = model.revision;
    assert!(!model.edit_source(limit.clone()).unwrap());
    assert_eq!(model.revision, revision);
    let exact = model.preview(view).unwrap();
    assert_eq!(complete(&exact).result.unwrap().bytes, 65536);

    assert_eq!(model.edit_source(format!("{limit}x")), Err(Refusal::InputTooLarge));
    assert_eq!(model.source.as_ref(), limit);
    assert_eq!(model.revision, revision);
    assert!(matches!(model.preview(view), Err(Refusal::InputTooLarge)));
    assert!(matches!(model.start_jobs(), Err(Refusal::InputTooLarge)));
    assert_eq!(model.admit(complete(&exact)), Admission::Canceled);
    model.edit_source("corrected".into()).unwrap();
    assert_eq!(model.revision, Revision(revision.0 + 1));
    assert_eq!(model.preview(view).unwrap().input.as_ref(), "corrected");
}

#[test]
fn rejected_edit_keeps_pending_previews_canceled_after_identical_repair() {
    let (mut model, primary) = model_with_view();
    let peer = model.open_view().unwrap();
    let views = [primary, peer];
    for view in views {
        let visible = model.preview(view).unwrap();
        assert_eq!(model.admit(complete(&visible)), Admission::Accepted);
    }

    let superseded = model.preview(primary).unwrap();
    let previews = views.map(|view| model.preview(view).unwrap());
    let [first_job, second_job] = model.start_jobs().unwrap();
    let document = model.document;
    let revision = model.revision;
    let source = model.source.clone();
    assert_eq!(model.outstanding(), 5);

    assert_eq!(model.edit_source("x".repeat(model::INPUT_LIMIT + 1)), Err(Refusal::InputTooLarge));
    for (view, work) in views.into_iter().zip(&previews) {
        assert!(model.view(view).unwrap().preview.is_none());
        assert_eq!(model.view(view).unwrap().pending, Some(work.ticket));
        assert!(model.should_cancel(work.ticket));
    }
    assert!(matches!(model.preview(primary), Err(Refusal::InputTooLarge)));
    assert!(matches!(model.start_jobs(), Err(Refusal::InputTooLarge)));
    assert!(!model.should_cancel(first_job.ticket));
    assert!(!model.should_cancel(second_job.ticket));
    assert_eq!(model.admit(complete(&second_job)), Admission::Accepted);

    assert_eq!(model.edit_source(source.to_string()), Ok(false));
    assert_eq!(model.input_error, None);
    assert_eq!(model.document, document);
    assert_eq!(model.revision, revision);
    assert!(std::sync::Arc::ptr_eq(&model.source, &source));

    assert_eq!(model.admit(complete(&superseded)), Admission::Superseded);
    for (view, work) in views.into_iter().zip(&previews) {
        assert!(model.should_cancel(work.ticket));
        assert_eq!(model.view(view).unwrap().pending, Some(work.ticket));
        assert_eq!(model.admit(complete(work)), Admission::Canceled);
        assert_eq!(model.admit(complete(work)), Admission::Duplicate);
        assert!(model.view(view).unwrap().preview.is_none());
        assert!(model.view(view).unwrap().pending.is_none());
    }
    assert_eq!(model.admit(complete(&first_job)), Admission::Accepted);
    assert_eq!(model.jobs[0].last, Some(complete(&first_job)));
    assert_eq!(model.jobs[1].last, Some(complete(&second_job)));
    assert!(model.jobs.iter().all(|slot| slot.pending.is_none()));
    assert_eq!(model.outstanding(), 0);

    for view in views {
        let fresh = model.preview(view).unwrap();
        assert_eq!(fresh.ticket.revision, revision);
        assert!(!model.should_cancel(fresh.ticket));
        assert_eq!(model.admit(complete(&fresh)), Admission::Accepted);
        assert_eq!(model.view(view).unwrap().preview.unwrap().ticket, fresh.ticket);
    }
    assert_eq!(model.outstanding(), 0);
}

#[test]
fn actual_open_refusal_ends_the_refmut_and_failed_native_open_retires_its_candidate() {
    let mut screen = screen();
    screen.shared.borrow_mut().model.open_view().unwrap();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);

    assert_eq!(screen.open(&mut cx), Err(Refusal::Busy.to_string()));
    assert_eq!(screen.shared.borrow().notice, Refusal::Busy.to_string());
    assert_eq!(screen.shared.borrow().model.live_views(), 2);

    let mut fresh = self::screen();
    assert!(fresh.open(&mut cx).is_err(), "manual context has no native route");
    assert_eq!(fresh.shared.borrow().model.live_views(), 1);
    assert!(fresh.auxiliary.is_none());
}

#[test]
fn action_registration_queries_and_ordinary_refusals_do_not_claim_success() {
    let mut registry = ActionRegistry::new();
    for definition in ACTIONS {
        registry.register(*definition).unwrap();
        registry.register(*definition).unwrap();
    }
    assert_eq!(registry.definitions().count(), 6);

    let mut screen = screen();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    let subject = ActionSubject::new(screen.lifetime);
    let before = screen.shared.borrow().model.outstanding();
    let claim = screen.evaluate_action(&PREVIEW.request(()), Some(&subject));
    assert!(matches!(
        claim,
        ActionClaim::Present {
            facts: ActionFacts {
                availability: ActionAvailability::Disabled(_),
                ..
            },
            ..
        }
    ));
    assert_eq!(screen.shared.borrow().model.outstanding(), before);
    assert!(matches!(screen.execute_action(&mut cx, &PREVIEW.request(()), &subject), ActionOutcome::Rejected(ActionRefusal::Disabled(_))));
    assert_eq!(screen.shared.borrow().model.outstanding(), 0);

    let transport = Transport::new(|| true).unwrap();
    screen.shared.borrow_mut().transport = Some(transport);
    screen.source_form.source.writer().set("x".repeat(model::INPUT_LIMIT + 1));
    let committed = screen.shared.borrow().model.source.clone();
    assert!(matches!(screen.execute_action(&mut cx, &PREVIEW.request(()), &subject), ActionOutcome::Rejected(ActionRefusal::Disabled(_))));
    assert_eq!(screen.shared.borrow().model.source, committed);
    assert_eq!(screen.shared.borrow().model.outstanding(), 0);
    assert_eq!(screen.source_form.drain(&cx), None, "command settled the emitted value once");
    assert_eq!(
        screen.execute_action(&mut cx, &PREVIEW.request(()), &ActionSubject::new(ViewLifetime(999))),
        ActionOutcome::Rejected(ActionRefusal::ObsoleteLifetime)
    );

    screen.shared.borrow_mut().model.edit_source("valid".into()).unwrap();
    let document = screen.shared.borrow().model.document;
    let job_subject = ActionSubject::new(document);
    assert_eq!(screen.execute_action(&mut cx, &JOBS.request(()), &job_subject), ActionOutcome::Handled);
    assert!(matches!(screen.execute_action(&mut cx, &JOBS.request(()), &job_subject), ActionOutcome::Rejected(ActionRefusal::Disabled(_))));
    assert_eq!(screen.shared.borrow().model.outstanding(), 2);
}

#[test]
fn real_pool_leases_are_bounded_and_settlement_admits_at_most_four_records() {
    let mut screen = screen();
    let (wake, notified) = mpsc::channel();
    screen.shared.borrow_mut().transport = Some(Transport::new(move || wake.send(()).is_ok()).unwrap());
    let ids = screen.shared.borrow().transport.as_ref().unwrap().pool.thread_count();
    assert_eq!(ids, ingress::POOL_SIZE);

    for _ in 0..WORKER_LIMIT {
        screen.shared.borrow_mut().preview(screen.lifetime).unwrap();
    }
    assert_eq!(screen.shared.borrow().leases.len(), 8, "even superseded work retains its lease until owner settlement");
    assert_eq!(screen.shared.borrow_mut().preview(screen.lifetime), Err(Refusal::Busy));

    while {
        let app = screen.shared.borrow();
        app.model.outstanding() > 0 || !app.leases.is_empty()
    } {
        notified.recv_timeout(Duration::from_secs(5)).unwrap();
        let before = screen.shared.borrow().model.outstanding();
        screen.settle();
        let after = screen.shared.borrow().model.outstanding();
        assert!(before - after <= DRAIN_BUDGET);
    }
    assert_eq!(screen.shared.borrow().leases.len(), 0);
    assert!(screen.shared.borrow().model.view(screen.lifetime).unwrap().preview.is_some());

    for _ in 0..24 {
        let view = screen.shared.borrow_mut().model.open_view().unwrap();
        let mut auxiliary = AnalysisScreen::new(Rc::clone(&screen.shared), view, false);
        screen.shared.borrow_mut().preview(view).unwrap();
        auxiliary.dispose();
        while {
            let app = screen.shared.borrow();
            app.model.outstanding() > 0 || !app.leases.is_empty()
        } {
            notified.recv_timeout(Duration::from_secs(5)).unwrap();
            screen.settle();
        }
        let app = screen.shared.borrow();
        assert_eq!(app.model.live_views(), 1);
        assert!(app.model.remembered() <= 16);
        assert_eq!(app.transport.as_ref().unwrap().pool.thread_count(), 2);
        assert_eq!(app.leases.len(), 0);
    }
}

#[test]
fn published_preview_stays_canceled_through_mounted_source_repair() {
    let mut screen = screen();
    let (wake, notified) = mpsc::channel();
    screen.shared.borrow_mut().transport = Some(Transport::new(move || wake.send(()).is_ok()).unwrap());

    let mut app = AppContext::new(Theme::light());
    let mut tree = WidgetTree::new();
    let parent_node = tree.create_root(Box::new(Flex::column()), None, 0);
    screen.mount(&mut ScreenFrameContext {
        app: &mut app,
        tree: &mut tree,
        parent_node,
    });
    let readouts = &screen.mounted.as_ref().unwrap().readouts;
    let preview = readouts[1].clone();
    let admission = readouts[6].clone();
    let preview_node = tree.resolve_widget(&preview).unwrap();
    let writer = screen.source_form.source.writer();
    let (ticket, source, revision) = {
        let mut application = screen.shared.borrow_mut();
        application.preview(screen.lifetime).unwrap();
        let model = &application.model;
        (model.view(screen.lifetime).unwrap().pending.unwrap(), model.source.clone(), model.revision)
    };

    // The worker sets its publication terminal before signaling this wake.
    notified.recv_timeout(Duration::from_secs(5)).unwrap();
    {
        let application = screen.shared.borrow();
        assert_eq!(application.transport.as_ref().unwrap().ingress.pending(), 1);
        assert_eq!(application.leases.len(), 1);
        let lease = &application.leases[0];
        assert_eq!(lease.ticket, ticket);
        assert!(lease.terminal_ready());
        assert_eq!(lease.terminal_failure(), None);
        assert!(!application.model.should_cancel(ticket));
    }

    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    {
        let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, Some(&mut tree));
        writer.set("x".repeat(model::INPUT_LIMIT + 1));
        screen.drain_source(&cx);
        assert_eq!(screen.shared.borrow().model.input_error, Some(Refusal::InputTooLarge));

        writer.set(source.to_string());
        screen.drain_source(&cx);
        {
            let application = screen.shared.borrow();
            assert_eq!(application.model.input_error, None);
            assert_eq!(application.model.revision, revision);
            assert!(std::sync::Arc::ptr_eq(&application.model.source, &source));
            assert!(application.model.should_cancel(ticket));
            assert_eq!(application.model.view(screen.lifetime).unwrap().pending, Some(ticket));
            assert_eq!(application.transport.as_ref().unwrap().ingress.pending(), 1);
            assert_eq!(application.leases.len(), 1);
        }

        screen.flush_pending_actions(&mut cx);
    }
    screen.update(&mut tree);

    let application = screen.shared.borrow();
    let view = application.model.view(screen.lifetime).unwrap();
    assert_eq!(application.model.last_admission, Some((ticket, Admission::Canceled)));
    assert_eq!(view.last, Some(Admission::Canceled));
    assert!(view.pending.is_none() && view.preview.is_none());
    assert_eq!(application.model.outstanding(), 0);
    assert!(application.leases.is_empty());
    assert_eq!(application.transport.as_ref().unwrap().ingress.pending(), 0);
    drop(application);

    assert_eq!(tree.resolve_widget(&preview), Ok(preview_node));
    assert_eq!(tree.read_widget(&preview, |label| label.text.clone()).unwrap(), "Preview: no current result");
    assert_eq!(tree.read_widget(&admission, |label| label.text.clone()).unwrap(), format!("Admission request {}: Canceled", ticket.request.0));
}

#[test]
fn actual_retained_screen_projection_is_narrow_idle_clean_and_refuses_a_retired_mount() {
    let mut screen = screen();
    let mut app = AppContext::new(Theme::light());
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    screen.mount(&mut ScreenFrameContext {
        app:         &mut app,
        tree:        &mut tree,
        parent_node: root,
    });
    assert!(screen.take_rebuild_flag());
    let mounted = screen.mounted.as_ref().unwrap();
    let title_node = tree
        .iter_nodes()
        .find_map(|(node, widget)| {
            widget
                .widget()
                .as_any()
                .downcast_ref::<Label>()
                .filter(|label| label.text == "Async Analysis")
                .map(|_| node)
        })
        .unwrap();
    let title = tree.widget_handle::<Label>(title_node).unwrap();
    let editor_node = tree
        .iter_nodes()
        .find_map(|(node, widget)| widget.widget().as_any().is::<TextArea>().then_some(node))
        .unwrap();
    let editor = tree.widget_handle::<TextArea>(editor_node).unwrap();
    let labels = mounted.readouts.clone();
    let ids: Vec<_> = tree.iter_nodes().map(|(node, widget)| (node, widget.widget().id())).collect();
    let clean = |tree: &mut WidgetTree| {
        let nodes: Vec<_> = tree.iter_nodes().map(|(node, _)| node).collect();
        for node in nodes {
            let widget = tree.node_mut(node).unwrap();
            widget.dirty_layout = false;
            widget.dirty_paint = false;
            widget.dirty_composition = false;
        }
    };
    clean(&mut tree);

    screen.update(&mut tree);
    assert!(tree.iter_nodes().all(|(_, node)| !node.dirty_layout && !node.dirty_paint));
    screen.shared.borrow_mut().notice = "One changed readout".into();
    screen.update(&mut tree);
    assert!(tree.node(tree.resolve_widget(&labels[5]).unwrap()).unwrap().dirty_layout);
    for handle in [&title, &labels[0], &labels[1], &labels[2], &labels[3], &labels[4]] {
        assert!(!tree.node(tree.resolve_widget(handle).unwrap()).unwrap().dirty_paint);
    }
    assert!(!tree.node(tree.resolve_widget(&editor).unwrap()).unwrap().dirty_layout);
    assert_eq!(tree.iter_nodes().map(|(node, widget)| (node, widget.widget().id())).collect::<Vec<_>>(), ids);
    assert!(!screen.take_rebuild_flag());

    let work = screen.shared.borrow_mut().model.preview(screen.lifetime).unwrap();
    assert_eq!(screen.shared.borrow_mut().model.admit(complete(&work)), Admission::Accepted);
    let retired = tree.resolve_widget(&labels[1]).unwrap();
    tree.remove_node(retired);
    screen.update(&mut tree);
    assert_eq!(tree.resolve_widget(&labels[1]), Err(WidgetAccessError::RetiredMount));
    assert!(screen.projection_error.is_some());
    assert_eq!(screen.shared.borrow().model.view(screen.lifetime).unwrap().preview.unwrap().ticket, work.ticket);
    assert_eq!(screen.shared.borrow_mut().model.admit(complete(&work)), Admission::Duplicate);

    clean(&mut tree);
    screen.update(&mut tree);
    assert!(tree.node(tree.resolve_widget(&labels[6]).unwrap()).unwrap().dirty_layout);
    for handle in [&title, &labels[0], &labels[2], &labels[3], &labels[4], &labels[5], &labels[7], &labels[8]] {
        assert!(!tree.node(tree.resolve_widget(handle).unwrap()).unwrap().dirty_paint);
    }
    clean(&mut tree);
    screen.update(&mut tree);
    assert!(tree.iter_nodes().all(|(_, node)| !node.dirty_layout && !node.dirty_paint));
    assert!(tree.resolve_widget(&title).is_ok());
}

#[test]
fn public_signal_delivery_rejects_a_closing_destination_without_redirecting_to_successor() {
    let old = WindowId(20);
    let fresh = WindowId(21);
    let mut lifecycle = LifecycleRegistry::new();
    assert!(lifecycle.register_window(old));
    assert!(lifecycle.activate_window(old));
    let mut bus = SignalBus::new();
    assert!(bus.enqueue(SignalEnvelope::system_to_window(old, SignalPayload::Empty)));
    assert!(lifecycle.begin_window_teardown(old));
    assert!(lifecycle.register_window(fresh));
    assert!(lifecycle.activate_window(fresh));

    let mut calls = Vec::new();
    deliver_signals(&mut bus, &lifecycle, |signal| calls.push(signal.target));
    assert!(calls.is_empty());
    assert_eq!(bus.pending_count(), 0);
    assert!(lifecycle.is_window_alive(fresh));
}

#[test]
fn mounted_cancel_close_and_fresh_reopen_preserve_document_results_and_refuse_old_projection() {
    let mut primary = screen();
    let shared = Rc::clone(&primary.shared);
    let view = shared.borrow_mut().model.open_view().unwrap();
    let mut auxiliary = AnalysisScreen::new(Rc::clone(&shared), view, false);
    let mut app = AppContext::new(Theme::light());
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let primary_parent = tree.add_child(root, Box::new(Flex::column()), None, 0);
    let auxiliary_parent = tree.add_child(root, Box::new(Flex::column()), None, 0);
    primary.mount(&mut ScreenFrameContext {
        app:         &mut app,
        tree:        &mut tree,
        parent_node: primary_parent,
    });
    auxiliary.mount(&mut ScreenFrameContext {
        app:         &mut app,
        tree:        &mut tree,
        parent_node: auxiliary_parent,
    });
    let old_labels = auxiliary.mounted.as_ref().unwrap().readouts.clone();
    let primary_labels = primary.mounted.as_ref().unwrap().readouts.clone();
    let canceled = shared.borrow_mut().model.preview(view).unwrap();
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);

    assert_eq!(auxiliary.execute_action(&mut cx, &CANCEL.request(()), &ActionSubject::new(view)), ActionOutcome::Handled);
    assert_eq!(shared.borrow_mut().model.admit(complete(&canceled)), Admission::Canceled);
    assert!(shared.borrow().model.view(view).unwrap().preview.is_none());

    let late = shared.borrow_mut().model.preview(view).unwrap();
    let [a, b] = shared.borrow_mut().model.start_jobs().unwrap();
    assert_eq!(shared.borrow().model.outstanding(), 3);
    assert!(shared.borrow().model.jobs.iter().all(|slot| slot.pending.is_some() && slot.last.is_none()));
    assert_eq!(auxiliary.window_close_requested(&mut cx), WindowCloseDecision::Close);
    assert!(shared.borrow().model.view(view).is_none());
    drop(cx);
    tree.clear_children(auxiliary_parent);
    drop(auxiliary);
    assert!(
        old_labels
            .iter()
            .all(|handle| tree.resolve_widget(handle) == Err(WidgetAccessError::RetiredMount))
    );

    let fresh_view = shared.borrow_mut().model.open_view().unwrap();
    assert_ne!(view, fresh_view);
    let mut fresh = AnalysisScreen::new(Rc::clone(&shared), fresh_view, false);
    fresh.mount(&mut ScreenFrameContext {
        app:         &mut app,
        tree:        &mut tree,
        parent_node: auxiliary_parent,
    });
    assert_eq!(shared.borrow_mut().model.admit(complete(&late)), Admission::RetiredOwner);
    assert!(shared.borrow().model.view(fresh_view).unwrap().preview.is_none());
    assert_eq!(shared.borrow_mut().model.admit(complete(&b)), Admission::Accepted);
    assert_eq!(shared.borrow_mut().model.admit(complete(&a)), Admission::Accepted);
    fresh.update(&mut tree);
    primary.update(&mut tree);

    let fresh_labels = fresh.mounted.as_ref().unwrap().readouts.clone();
    for (slot, work) in [(3, &a), (4, &b)] {
        let expected = format!("{:?} r{}: {}", work.ticket.owner, work.ticket.revision.0, complete(work).result.unwrap());
        assert_eq!(tree.read_widget(&fresh_labels[slot], |label| label.text.clone()).unwrap(), expected);
        assert_eq!(tree.read_widget(&primary_labels[slot], |label| label.text.clone()).unwrap(), expected);
    }
    assert!(primary_labels.iter().all(|handle| tree.resolve_widget(handle).is_ok()));
    assert_eq!(shared.borrow().model.live_views(), 2);

    let mounts: Vec<_> = fresh_labels
        .iter()
        .map(|handle| {
            let node = tree.resolve_widget(handle).unwrap();
            (node, tree.widget_id_for_node(node).unwrap())
        })
        .collect();
    for (node, _) in &mounts {
        let node = tree.node_mut(*node).unwrap();
        node.dirty_layout = false;
        node.dirty_paint = false;
        node.dirty_composition = false;
    }
    fresh.update(&mut tree);
    for (handle, (node, id)) in fresh_labels.iter().zip(&mounts) {
        assert_eq!(tree.resolve_widget(handle), Ok(*node));
        assert_eq!(tree.widget_id_for_node(*node), Some(*id));
        let node = tree.node(*node).unwrap();
        assert!(!node.dirty_layout && !node.dirty_paint && !node.dirty_composition);
    }

    tree.remove_node(mounts[1].0);
    shared.borrow_mut().notice = "Live notice after readout retirement".into();
    fresh.update(&mut tree);
    assert_eq!(tree.resolve_widget(&fresh_labels[1]), Err(WidgetAccessError::RetiredMount));
    assert_eq!(fresh.projection_error.as_deref(), Some(WidgetAccessError::RetiredMount.to_string().as_str()));
    assert_eq!(tree.resolve_widget(&fresh_labels[5]), Ok(mounts[5].0));
    assert_eq!(tree.widget_id_for_node(mounts[5].0), Some(mounts[5].1));
    assert_eq!(tree.read_widget(&fresh_labels[5], |label| label.text.clone()).unwrap(), "Live notice after readout retirement");
    assert!(tree.node(mounts[5].0).unwrap().dirty_layout && tree.node(mounts[5].0).unwrap().dirty_paint);
    for (slot, work) in [(3, &a), (4, &b)] {
        let expected = format!("{:?} r{}: {}", work.ticket.owner, work.ticket.revision.0, complete(work).result.unwrap());
        assert_eq!(tree.read_widget(&fresh_labels[slot], |label| label.text.clone()).unwrap(), expected);
        assert_eq!(tree.read_widget(&primary_labels[slot], |label| label.text.clone()).unwrap(), expected);
        assert_eq!(tree.resolve_widget(&fresh_labels[slot]), Ok(mounts[slot].0));
    }
    assert_eq!(shared.borrow().model.jobs[0].last, Some(complete(&a)));
    assert_eq!(shared.borrow().model.jobs[1].last, Some(complete(&b)));
    assert!(shared.borrow().model.view(fresh_view).unwrap().preview.is_none());
    assert_eq!(shared.borrow().model.live_views(), 2);

    let request = JOBS.request(());
    let claims = [primary.evaluate_action(&request, None), fresh.evaluate_action(&request, None)];
    for claim in claims {
        assert!(matches!(claim, ActionClaim::Present { subject, .. } if subject == ActionSubject::new(shared.borrow().model.document)));
    }
}
