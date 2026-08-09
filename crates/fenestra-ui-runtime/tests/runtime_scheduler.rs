mod support;

use fenestra_ui_ir::prototype::PropertyValue;
use fenestra_ui_runtime::prototype::{
    QueueCapacity, SchedulerAction, SchedulerCapacity, SchedulerTick, UiRuntime, UiScheduler,
};

use support::{WIDTH, capacity, construction};

fn scheduler() -> UiScheduler {
    let runtime = UiRuntime::new(construction(), capacity()).expect("runtime should initialize");
    let scheduler_capacity = SchedulerCapacity::new(
        QueueCapacity::new(1, 80, 8),
        QueueCapacity::new(4, 128, 8),
        QueueCapacity::new(1, 40, 8),
        QueueCapacity::new(2, 80, 8),
    );

    UiScheduler::new(runtime, scheduler_capacity).expect("scheduler capacity should be valid")
}

#[test]
fn true_noop_schedules_no_visual_work() {
    let mut scheduler = scheduler();
    let before = scheduler.committed();
    let transaction = scheduler.begin_transaction();

    let summary = scheduler
        .commit(transaction, SchedulerTick::new(10))
        .expect("empty transaction should commit");

    assert!(summary.is_empty());
    assert_eq!(summary.generation(), before.generation());
    assert!(before.shares_state_with(&scheduler.committed()));
    assert_eq!(
        scheduler
            .next_action(SchedulerTick::new(10))
            .expect("action tick should be monotonic"),
        None
    );

    let visual = scheduler.stats().visual();
    assert_eq!(visual.items(), 0);
    assert_eq!(visual.accounted_bytes(), 0);
    assert_eq!(visual.earliest_tick(), None);
    assert_eq!(visual.latest_tick(), None);
}

#[test]
fn commits_before_frame_ready_keep_one_request_for_the_latest_generation() {
    let mut scheduler = scheduler();
    let root = scheduler.committed().root();

    for (tick, width, generation) in [(10, 130, 1), (20, 140, 2), (30, 150, 3)] {
        let mut transaction = scheduler.begin_transaction();
        transaction
            .set_property(root, WIDTH, PropertyValue::ScalarI32(width))
            .expect("property write should stage");

        let summary = scheduler
            .commit(transaction, SchedulerTick::new(tick))
            .expect("property write should commit");

        assert!(!summary.is_empty());
        assert_eq!(summary.generation().get(), generation);

        if generation == 1 {
            assert!(matches!(
                scheduler
                    .next_action(SchedulerTick::new(tick))
                    .expect("action tick should be monotonic"),
                Some(SchedulerAction::RequestFrame)
            ));
        } else {
            assert_eq!(
                scheduler
                    .next_action(SchedulerTick::new(tick))
                    .expect("action tick should be monotonic"),
                None
            );
        }
    }

    assert_eq!(scheduler.committed().generation().get(), 3);
    assert_eq!(
        scheduler.committed().property(root, WIDTH),
        Some(&PropertyValue::ScalarI32(150))
    );

    let visual = scheduler.stats().visual();
    assert_eq!(visual.items(), 1);
    assert_eq!(visual.accounted_bytes(), 40);
    assert_eq!(visual.earliest_tick(), Some(SchedulerTick::new(10)));
    assert_eq!(visual.latest_tick(), Some(SchedulerTick::new(30)));
}
