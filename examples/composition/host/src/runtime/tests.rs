use super::*;
use crate::{
    model::{Admission, Owner},
    transport::tests as producer,
};
use halcyon_composition_components::DraftKey;
use std::{sync::mpsc, time::Duration};

#[test]
fn shared_owner_enforces_eight_leases_one_job_per_document_and_four_record_retirement() {
    let runtime = Runtime::new();
    let a = runtime.documents.open(DraftKey::new(0).unwrap(), DocumentId::A).unwrap().id;
    let b = runtime.documents.open(DraftKey::new(4).unwrap(), DocumentId::A).unwrap().id;
    runtime.attach(a, DocumentId::A);
    runtime.attach(b, DocumentId::A);
    let (wake, notified) = mpsc::channel();
    *runtime.transport.borrow_mut() = Some(Rc::new(Transport::prepare(move || wake.send(()).is_ok()).unwrap()));
    let route = runtime.route().unwrap();
    runtime.job(DocumentId::A).unwrap();
    let document = producer::take(&route);
    assert_eq!(runtime.job(DocumentId::A), Err(Refusal::Busy));
    let mut held = vec![document];
    for index in 1..8 {
        runtime.preview(if index % 2 == 0 { a } else { b }, DocumentId::A).unwrap();
        held.push(producer::take(&route));
    }
    assert_eq!(runtime.capacity(), Err(Refusal::Busy));
    assert_eq!(runtime.leases.borrow().len(), 8);
    assert_eq!(runtime.ledger.borrow().outstanding(), 8);
    assert_eq!(route.thread_count(), 2);
    runtime.retire(b);
    assert!(
        held.iter()
            .filter(|held| held.completion.ticket.owner == Owner::Preview(b))
            .all(|held| runtime.ledger.borrow().should_cancel(held.completion.ticket))
    );
    assert!(!runtime.ledger.borrow().should_cancel(held[0].completion.ticket));
    for held in &held {
        held.publish();
    }
    runtime.settle();
    assert_eq!(runtime.ledger.borrow().outstanding(), 4);
    runtime.settle();
    assert_eq!(runtime.ledger.borrow().outstanding(), 0);
    assert_eq!(runtime.leases.borrow().len(), 8);
    assert_eq!(runtime.capacity(), Err(Refusal::Busy));
    let document_completion = held[0].completion;
    for held in held {
        held.finish();
    }
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    runtime.settle();
    assert_eq!(runtime.leases.borrow().len(), 4);
    runtime.settle();
    assert!(runtime.leases.borrow().is_empty());
    assert_eq!(runtime.ledger.borrow().jobs[0], Some(document_completion));
    assert_eq!(runtime.ledger.borrow_mut().admit(document_completion, &runtime.documents), Admission::Duplicate);
    assert_eq!(runtime.ledger.borrow().remembered(), 8);
    while notified.try_recv().is_ok() {}
    runtime.settle();
    assert!(notified.try_recv().is_err(), "empty shared owner does not schedule an idle wake");
    drop(route);
    producer::stop(Rc::try_unwrap(runtime.transport.borrow_mut().take().unwrap()).ok().unwrap());
}

#[test]
fn final_runtime_owner_closes_the_same_two_workers_without_a_ui_join() {
    let runtime = Rc::new(Runtime::new());
    *runtime.transport.borrow_mut() = Some(Rc::new(Transport::prepare(|| true).unwrap()));
    let route = runtime.route().unwrap();
    let closed = producer::closed_probe(&route);
    drop(route);
    let handles = {
        let mut transport = runtime.transport.borrow_mut();
        producer::take_join_handles(Rc::get_mut(transport.as_mut().unwrap()).unwrap())
    };
    assert_eq!(handles.len(), 2);
    let second = Rc::clone(&runtime);
    drop(runtime);
    assert!(!closed());
    drop(second);
    assert!(closed());
    for handle in handles {
        handle.join().unwrap();
    }
}
