use fenestra_ui_ir::prototype::PropertyValue;
use fenestra_ui_runtime::prototype::{
    CallbackFinish, HeadlessPoint, HeadlessRect, HeadlessSurface, SchedulerAction, SchedulerTick,
    TransactionErrorKind,
};
use fenestra_ui_testkit::prototype::{
    FakeCallbackDepthV1, FakeFrameReadyDeliveryV1, FakeRendererModeV1, FakeRendererOfferOutcomeV1,
    HeadlessPointerMutationV1, HeadlessPointerScriptV1, HeadlessPointerTargetV1,
    SemanticOperationV1,
};

use crate::fixture_support::{
    COLOR, HEIGHT, INSERTED_KEY, SECOND_KEY, WIDTH, container_path, control_path, item_path,
    items_path, node_id, rgba, root_path,
};
use crate::support::{Spine, stable_ids};

fn tick(value: u64) -> SchedulerTick {
    SchedulerTick::new(value)
}

fn point(x: i32, y: i32) -> HeadlessPoint {
    HeadlessPoint::new(x, y)
}

pub fn run() {
    let mut spine = Spine::new();
    let initial = spine.assert_projection(0);
    let root = node_id(&initial, &root_path());
    let container = node_id(&initial, &container_path());
    let control = node_id(&initial, &control_path());
    let first = node_id(&initial, &item_path(10));
    let second = node_id(&initial, &item_path(SECOND_KEY));
    let stable = [
        (root_path(), root),
        (container_path(), container),
        (control_path(), control),
        (item_path(10), first),
    ];
    let control_capture = spine
        .platform
        .capture_headless_pointer(&spine.scheduler, &spine.fixture, point(5, 5))
        .expect("tick zero control should be hit-testable");
    let retired_capture = spine
        .platform
        .capture_headless_pointer(&spine.scheduler, &spine.fixture, point(5, 22))
        .expect("tick zero second item should be hit-testable");
    assert_eq!(
        control_capture.target(),
        HeadlessPointerTargetV1::StaticControl
    );
    assert_eq!(retired_capture.target(), HeadlessPointerTargetV1::Key(20));

    let color = SemanticOperationV1::SetProperty {
        node: control_path(),
        property: COLOR,
        value: rgba([20, 30, 40, 255]),
    };
    let callback = spine
        .platform
        .run_headless_pointer_callback(
            &mut spine.scheduler,
            &spine.fixture,
            HeadlessPointerScriptV1::new(
                point(5, 5),
                FakeCallbackDepthV1::Nested,
                Some(HeadlessPointerMutationV1::new(
                    COLOR,
                    rgba([20, 30, 40, 255]),
                )),
            ),
            tick(1),
        )
        .expect("tick one pointer callback should defer");
    assert_eq!(callback.target(), HeadlessPointerTargetV1::StaticControl);
    assert_eq!(callback.deepest_depth(), 2);
    assert!(callback.shares_entry_snapshot());
    assert_eq!(
        callback.finish(),
        CallbackFinish::Deferred {
            operation_count: 1,
            accounted_bytes: 80,
        }
    );
    assert!(spine.scheduler.committed().shares_state_with(&initial));
    assert_eq!(spine.scheduler.committed().generation().get(), 0);
    assert_eq!(spine.scheduler.stats().deferred().items(), 1);
    assert_eq!(spine.scheduler.stats().deferred().accounted_bytes(), 80);
    assert_eq!(spine.scheduler.stats().visual().items(), 0);
    spine.apply_oracle(&color);
    assert_eq!(spine.next_action(2), Some(SchedulerAction::RequestFrame));
    stable_ids(&spine.assert_projection(1), &stable);
    drop(initial);
    assert_eq!(spine.scheduler.stats().visual().items(), 1);
    assert_eq!(
        spine.scheduler.stats().visual().earliest_tick(),
        Some(tick(2))
    );

    spine.commit_operation(
        &SemanticOperationV1::InsertKeyed {
            fragment: items_path(),
            key: INSERTED_KEY,
            final_index: 1,
        },
        3,
        2,
    );
    let inserted = node_id(&spine.scheduler.committed(), &item_path(INSERTED_KEY));
    stable_ids(&spine.scheduler.committed(), &stable);
    assert_eq!(spine.next_action(3), None);

    spine.commit_operation(
        &SemanticOperationV1::MoveKeyed {
            fragment: items_path(),
            key: INSERTED_KEY,
            final_index: 2,
        },
        4,
        3,
    );
    stable_ids(&spine.scheduler.committed(), &stable);
    assert_eq!(
        node_id(&spine.scheduler.committed(), &item_path(20)),
        second
    );
    assert_eq!(
        node_id(&spine.scheduler.committed(), &item_path(30)),
        inserted
    );
    assert_eq!(spine.next_action(4), None);

    spine.commit_operation(
        &SemanticOperationV1::UpdateKeyed {
            fragment: items_path(),
            key: INSERTED_KEY,
            property: HEIGHT,
            value: PropertyValue::ScalarI32(14),
        },
        5,
        4,
    );
    stable_ids(&spine.scheduler.committed(), &stable);
    assert_eq!(
        node_id(&spine.scheduler.committed(), &item_path(30)),
        inserted
    );
    assert_eq!(spine.next_action(5), None);

    spine.commit_operation(
        &SemanticOperationV1::RemoveKeyed {
            fragment: items_path(),
            key: SECOND_KEY,
        },
        6,
        5,
    );
    stable_ids(&spine.scheduler.committed(), &stable);
    assert_eq!(
        node_id(&spine.scheduler.committed(), &item_path(30)),
        inserted
    );
    assert_eq!(spine.scheduler.committed().template(second), None);
    let before_stale = spine.scheduler.committed();
    let stats_before_stale = spine.scheduler.stats();
    let stale = spine
        .platform
        .run_headless_captured_callback(
            &mut spine.scheduler,
            &retired_capture,
            FakeCallbackDepthV1::Nested,
            HeadlessPointerMutationV1::new(WIDTH, PropertyValue::ScalarI32(41)),
            tick(6),
        )
        .expect("stale capture should defer before validation");
    assert_eq!(stale.target(), HeadlessPointerTargetV1::Key(20));
    assert_eq!(
        stale.finish(),
        CallbackFinish::Deferred {
            operation_count: 1,
            accounted_bytes: 80
        }
    );
    let error = spine
        .scheduler
        .next_action(tick(6))
        .expect_err("retired target should fail only at publication");
    assert_eq!(
        error.kind(),
        fenestra_ui_runtime::prototype::SchedulerErrorKind::Transaction(
            TransactionErrorKind::MissingNode,
        )
    );
    assert_eq!(error.operation_index(), Some(0));
    assert!(spine.scheduler.committed().shares_state_with(&before_stale));
    assert_eq!(spine.scheduler.stats(), stats_before_stale);
    assert_eq!(spine.next_action(6), None);
    drop(before_stale);

    let resized = HeadlessSurface::new(90, 70);
    spine
        .oracle
        .resize(resized)
        .expect("tick seven desired resize should apply");
    let before_resize = spine.scheduler.committed();
    let visual_before_resize = spine.scheduler.stats().visual();
    let resize = spine
        .platform
        .run_headless_resize_callback(&mut spine.scheduler, resized, tick(7))
        .expect("tick seven resize should defer");
    assert_eq!(
        resize.finish(),
        CallbackFinish::Deferred {
            operation_count: 1,
            accounted_bytes: 80
        }
    );
    assert!(
        spine
            .scheduler
            .committed()
            .shares_state_with(&before_resize)
    );
    assert_eq!(spine.scheduler.stats().deferred().items(), 1);
    assert_eq!(spine.scheduler.stats().deferred().accounted_bytes(), 80);
    assert_eq!(spine.scheduler.stats().visual(), visual_before_resize);
    assert_eq!(spine.next_action(7), None);
    let generation_six = spine.assert_projection(6);
    drop(before_resize);
    stable_ids(&generation_six, &stable);
    assert_eq!(node_id(&generation_six, &item_path(30)), inserted);
    let projection = generation_six
        .headless_projection()
        .expect("projection should exist");
    let root_geometry = projection
        .geometries()
        .find(|record| record.node() == root)
        .expect("root geometry should exist");
    assert_eq!(root_geometry.bounds(), HeadlessRect::new(0, 0, 100, 80));
    assert_eq!(root_geometry.clip(), HeadlessRect::new(0, 0, 90, 70));
    let visual_at_seven = spine.scheduler.stats().visual();
    assert_eq!(visual_at_seven.items(), 1);
    assert_eq!(visual_at_seven.earliest_tick(), Some(tick(2)));
    assert_eq!(visual_at_seven.latest_tick(), Some(tick(7)));

    spine
        .oracle
        .resize(resized)
        .expect("identical desired resize should be a no-op");
    let repeated_resize = spine
        .platform
        .run_headless_resize_callback(&mut spine.scheduler, resized, tick(8))
        .expect("tick eight identical resize should defer");
    assert_eq!(
        repeated_resize.finish(),
        CallbackFinish::Deferred {
            operation_count: 1,
            accounted_bytes: 80,
        }
    );
    assert_eq!(spine.next_action(8), None);
    assert!(
        spine
            .scheduler
            .committed()
            .shares_state_with(&generation_six)
    );
    assert_eq!(spine.scheduler.stats().visual(), visual_at_seven);
    spine.assert_projection(6);

    assert_eq!(
        spine
            .platform
            .frame_ready(&mut spine.scheduler, tick(8))
            .expect("tick eight frame-ready should deliver"),
        FakeFrameReadyDeliveryV1::Accepted
    );
    let token_zero_frame = spine.take_offer(8);
    assert_eq!(token_zero_frame.id().get(), 0);
    assert_eq!(token_zero_frame.generation().get(), 6);
    assert_eq!(token_zero_frame.earliest_tick(), tick(2));
    assert_eq!(token_zero_frame.latest_tick(), tick(7));
    let retained_token_zero = token_zero_frame.snapshot().clone();
    let FakeRendererOfferOutcomeV1::Accepted(token_zero) =
        spine.offer(token_zero_frame, FakeRendererModeV1::Late, 8)
    else {
        panic!("tick eight should accept late token zero");
    };
    assert_eq!(token_zero.epoch().get(), 0);
    assert_eq!(token_zero.token(), 0);
    assert_eq!(spine.scheduler.stats().in_flight().items(), 1);
    assert_eq!(spine.scheduler.stats().in_flight().accounted_bytes(), 40);
    assert_eq!(
        spine.scheduler.stats().in_flight().earliest_tick(),
        Some(tick(8))
    );
    assert_eq!(
        spine.scheduler.stats().in_flight().latest_tick(),
        Some(tick(8))
    );
    assert_eq!(spine.renderer.stats().items(), 1);
    assert_eq!(spine.renderer.stats().accounted_bytes(), 96);
    assert_eq!(spine.renderer.stats().earliest_tick(), Some(tick(8)));
    assert_eq!(spine.renderer.stats().latest_tick(), Some(tick(8)));
    drop(generation_six);

    crate::lifecycle::run_second_half(
        spine,
        stable,
        control,
        inserted,
        retained_token_zero,
        token_zero,
    );
}
