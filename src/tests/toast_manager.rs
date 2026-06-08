use crate::model::toast::ToastManager;

#[test]
fn hidden_toasts_continue_lifecycle_after_capacity_eviction() {
    let mut manager = ToastManager::new();

    for i in 0..5 {
        manager.push(format!("first {i}"), 100, None);
    }
    manager.advance_lifecycle(0, false, 0, 10);

    for i in 0..5 {
        manager.push(format!("second {i}"), 100, None);
    }

    let stats = manager.stats();
    assert_eq!(stats.total_pushed, 10);
    assert_eq!(stats.visible + stats.pending, 5);
    assert_eq!(stats.exiting, 5);
    assert_eq!(stats.capacity_evictions, 5);
    assert_eq!(stats.render_tracked, 5);

    manager.advance_lifecycle(1_000, false, 0, 10);
    manager.advance_lifecycle(1_010, false, 0, 10);
    manager.flush_dismissed();

    let stats = manager.stats();
    assert_eq!(stats.queue_len, 5);
    assert_eq!(stats.active, 5);
    assert_eq!(stats.visible, 5);
    assert_eq!(stats.flushed_dismissed, 5);

    manager.advance_lifecycle(1_100, false, 0, 10);
    manager.advance_lifecycle(1_110, false, 0, 10);
    manager.flush_dismissed();

    let stats = manager.stats();
    assert_eq!(stats.queue_len, 0);
    assert_eq!(stats.active, 0);
    assert_eq!(stats.flushed_dismissed, 10);
}

#[test]
fn repeated_bursts_always_admit_new_visible_entries() {
    let mut manager = ToastManager::new();

    for burst in 0..3 {
        for i in 0..5 {
            manager.push(format!("burst {burst}.{i}"), 100, None);
        }

        let stats = manager.stats();
        assert_eq!(stats.pending + stats.visible, 5);
        assert_eq!(stats.render_tracked, 5);

        let start = burst * 1_000;
        manager.advance_lifecycle(start, false, 0, 10);
        manager.advance_lifecycle(start + 100, false, 0, 10);
        manager.advance_lifecycle(start + 110, false, 0, 10);
        manager.flush_dismissed();
    }

    let stats = manager.stats();
    assert_eq!(stats.total_pushed, 15);
    assert_eq!(stats.queue_len, 0);
    assert_eq!(stats.active, 0);
}
