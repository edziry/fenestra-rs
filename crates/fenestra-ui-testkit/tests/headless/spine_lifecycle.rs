use fenestra_ui_ir::prototype::PropertyValue;
use fenestra_ui_runtime::prototype::{
    CommittedRuntimeSnapshot, CompletionWatermark, ControlAdmission, HeadlessPoint, NodeId,
    SchedulerAction, SchedulerInput, SchedulerInputResult, SchedulerState, SchedulerTick,
    SubmissionId,
};
use fenestra_ui_testkit::prototype::{
    FakeControlDeliveryV1, FakeFrameReadyDeliveryV1, FakeRendererModeV1,
    FakeRendererOfferOutcomeV1, HeadlessPointerTargetV1, SemanticOperationV1,
};

use crate::fixture_support::{
    COLOR, INSERTED_KEY, VISIBLE, WIDTH, control_path, item_path, node_id, rgba, root_path,
};
use crate::support::{Spine, StableNodes, stable_ids};

fn tick(value: u64) -> SchedulerTick {
    SchedulerTick::new(value)
}

pub fn run_second_half(
    mut spine: Spine,
    stable: StableNodes,
    control: NodeId,
    inserted: NodeId,
    token_zero_snapshot: CommittedRuntimeSnapshot,
    token_zero: SubmissionId,
) {
    spine.commit_operation(
        &SemanticOperationV1::SetProperty {
            node: control_path(),
            property: VISIBLE,
            value: PropertyValue::Bool(false),
        },
        9,
        7,
    );
    stable_ids(&spine.scheduler.committed(), &stable);
    assert_eq!(
        node_id(&spine.scheduler.committed(), &item_path(INSERTED_KEY)),
        inserted
    );
    assert_eq!(spine.next_action(9), Some(SchedulerAction::RequestFrame));
    let current = spine
        .platform
        .capture_headless_pointer(&spine.scheduler, &spine.fixture, HeadlessPoint::new(5, 5))
        .expect("current projection should remain queryable");
    assert_eq!(current.target(), HeadlessPointerTargetV1::None);
    assert_eq!(
        token_zero_snapshot
            .headless_projection()
            .expect("retained frame should keep its projection")
            .hit_test(HeadlessPoint::new(5, 5)),
        Some(control)
    );
    drop(token_zero_snapshot);

    spine.commit_operation(
        &SemanticOperationV1::SetProperty {
            node: root_path(),
            property: WIDTH,
            value: PropertyValue::ScalarI32(84),
        },
        10,
        8,
    );
    stable_ids(&spine.scheduler.committed(), &stable);
    assert_eq!(spine.next_action(10), None);
    assert_eq!(
        spine.scheduler.stats().visual().earliest_tick(),
        Some(tick(9))
    );
    assert_eq!(
        spine.scheduler.stats().visual().latest_tick(),
        Some(tick(10))
    );

    assert_eq!(
        spine
            .platform
            .frame_ready(&mut spine.scheduler, tick(11))
            .expect("tick eleven frame-ready should deliver"),
        FakeFrameReadyDeliveryV1::Accepted
    );
    let failed = spine.take_offer(11);
    assert_eq!(failed.id().get(), 1);
    let failed_id = failed.id();
    let failed_snapshot = failed.snapshot().clone();
    let failed_invalidation = failed.invalidation();
    let failed_earliest = failed.earliest_tick();
    let failed_latest = failed.latest_tick();
    assert_eq!(failed.generation().get(), 8);
    assert_eq!(failed_earliest, tick(9));
    assert_eq!(failed_latest, tick(10));
    assert_eq!(
        spine.offer(failed, FakeRendererModeV1::Fail, 11),
        FakeRendererOfferOutcomeV1::Rejected(failed_id)
    );
    assert_eq!(spine.renderer.stats().items(), 1);
    assert_eq!(spine.renderer.stats().accounted_bytes(), 96);
    let retry = spine.take_offer(11);
    assert_eq!(retry.id().get(), 2);
    assert_ne!(retry.id(), failed_id);
    assert_eq!(retry.generation().get(), 8);
    assert!(retry.snapshot().shares_state_with(&failed_snapshot));
    assert_eq!(retry.invalidation(), failed_invalidation);
    assert_eq!(retry.earliest_tick(), failed_earliest);
    assert_eq!(retry.latest_tick(), failed_latest);
    drop(failed_snapshot);
    let FakeRendererOfferOutcomeV1::Accepted(token_one) =
        spine.offer(retry, FakeRendererModeV1::Late, 11)
    else {
        panic!("fresh retry should accept late token one");
    };
    assert_eq!(token_one.epoch().get(), 0);
    assert_eq!(token_one.token(), 1);
    assert_eq!(spine.renderer.stats().items(), 2);
    assert_eq!(spine.renderer.stats().accounted_bytes(), 192);
    assert_eq!(spine.renderer.stats().earliest_tick(), Some(tick(8)));
    assert_eq!(spine.renderer.stats().latest_tick(), Some(tick(11)));
    assert_eq!(spine.scheduler.stats().in_flight().items(), 2);
    assert_eq!(spine.scheduler.stats().in_flight().accounted_bytes(), 80);
    assert_eq!(
        spine.scheduler.stats().in_flight().earliest_tick(),
        Some(tick(8))
    );
    assert_eq!(
        spine.scheduler.stats().in_flight().latest_tick(),
        Some(tick(11))
    );

    let FakeControlDeliveryV1::Accepted(ControlAdmission::Accepted(completion_zero_sequence)) =
        spine
            .renderer
            .complete(
                &mut spine.scheduler,
                CompletionWatermark::from_submission(token_zero),
                tick(12),
            )
            .expect("tick twelve should admit token-zero completion")
    else {
        panic!("token-zero completion should receive one control sequence");
    };
    assert_eq!(completion_zero_sequence.get(), 0);
    assert_eq!(spine.renderer.stats().items(), 1);
    assert_eq!(spine.renderer.stats().accounted_bytes(), 96);
    assert_eq!(spine.renderer.stats().earliest_tick(), Some(tick(11)));
    assert_eq!(spine.renderer.stats().latest_tick(), Some(tick(11)));
    assert_eq!(spine.scheduler.stats().in_flight().items(), 2);
    assert_eq!(spine.scheduler.stats().in_flight().accounted_bytes(), 80);
    assert_eq!(spine.next_action(13), None);
    assert_eq!(spine.scheduler.stats().in_flight().items(), 1);
    assert_eq!(spine.scheduler.stats().in_flight().accounted_bytes(), 40);
    assert_eq!(
        spine.scheduler.stats().in_flight().earliest_tick(),
        Some(tick(11))
    );
    assert_eq!(
        spine.scheduler.stats().in_flight().latest_tick(),
        Some(tick(11))
    );

    spine.commit_operation(
        &SemanticOperationV1::SetProperty {
            node: root_path(),
            property: COLOR,
            value: rgba([9, 9, 9, 255]),
        },
        14,
        9,
    );
    stable_ids(&spine.scheduler.committed(), &stable);
    assert_eq!(spine.next_action(14), Some(SchedulerAction::RequestFrame));
    assert_eq!(
        spine
            .platform
            .frame_ready(&mut spine.scheduler, tick(15))
            .expect("tick fifteen frame-ready should deliver"),
        FakeFrameReadyDeliveryV1::Accepted
    );
    let lost = spine.take_offer(15);
    assert_eq!(lost.id().get(), 3);
    assert_eq!(lost.generation().get(), 9);
    let before_loss = spine.renderer.stats();
    let FakeRendererOfferOutcomeV1::Loss(FakeControlDeliveryV1::Accepted(
        ControlAdmission::Accepted(loss_sequence),
    )) = spine.offer(lost, FakeRendererModeV1::Loss, 15)
    else {
        panic!("tick fifteen should admit renderer loss");
    };
    assert_eq!(loss_sequence.get(), 1);
    assert_eq!(spine.renderer.stats(), before_loss);
    assert_eq!(spine.renderer.stats().last_accepted(), Some(token_one));
    assert_eq!(
        spine.renderer.stats().completed(),
        Some(CompletionWatermark::from_submission(token_zero))
    );
    assert_eq!(spine.scheduler.stats().in_flight().items(), 1);
    assert_eq!(spine.scheduler.stats().visual().items(), 1);

    let first_shutdown = spine
        .scheduler
        .process_input(SchedulerInput::RequestShutdown, tick(15))
        .expect("shutdown reserve should remain available");
    let SchedulerInputResult::Control(ControlAdmission::Accepted(shutdown_sequence)) =
        first_shutdown
    else {
        panic!("first shutdown should accept one sequence");
    };
    assert_eq!(shutdown_sequence.get(), 2);
    let duplicate_shutdown = spine
        .scheduler
        .process_input(SchedulerInput::RequestShutdown, tick(15))
        .expect("same-tick shutdown should be idempotent");
    assert_eq!(
        duplicate_shutdown,
        SchedulerInputResult::Control(ControlAdmission::AlreadyAccepted(shutdown_sequence))
    );
    assert_eq!(spine.scheduler.stats().controls().items(), 2);
    assert_eq!(spine.scheduler.stats().controls().accounted_bytes(), 64);
    assert_eq!(spine.scheduler.stats().visual().items(), 1);
    spine.assert_bounds();

    assert_eq!(spine.next_action(16), None);
    assert_eq!(spine.scheduler.state(), SchedulerState::Faulted);
    assert_eq!(spine.scheduler.stats().visual().items(), 0);
    assert_eq!(spine.scheduler.stats().in_flight().items(), 1);
    assert_eq!(spine.renderer.stats().items(), 1);
    assert_eq!(
        spine.next_action(17),
        Some(SchedulerAction::StopRenderer(shutdown_sequence))
    );
    assert_eq!(spine.scheduler.state(), SchedulerState::Draining);
    assert_eq!(spine.renderer.stats().items(), 1);

    assert_eq!(spine.scheduler.stats().in_flight().items(), 1);
    assert_eq!(spine.scheduler.stats().in_flight().accounted_bytes(), 40);
    assert_eq!(
        spine.scheduler.stats().in_flight().earliest_tick(),
        Some(tick(11))
    );
    assert_eq!(
        spine.scheduler.stats().in_flight().latest_tick(),
        Some(tick(11))
    );
    let FakeControlDeliveryV1::Accepted(ControlAdmission::Accepted(completion_one_sequence)) =
        spine
            .renderer
            .complete(
                &mut spine.scheduler,
                CompletionWatermark::from_submission(token_one),
                tick(18),
            )
            .expect("tick eighteen should admit the final completion")
    else {
        panic!("token-one completion should receive one control sequence");
    };
    assert_eq!(completion_one_sequence.get(), 3);
    assert_eq!(spine.renderer.stats().items(), 0);
    assert_eq!(spine.renderer.stats().accounted_bytes(), 0);
    assert_eq!(spine.scheduler.state(), SchedulerState::Draining);
    assert_eq!(spine.scheduler.stats().in_flight().items(), 1);
    assert_eq!(spine.next_action(19), None);
    assert_eq!(spine.scheduler.state(), SchedulerState::Stopped);
    let stats = spine.scheduler.stats();
    assert_eq!(stats.deferred().items(), 0);
    assert_eq!(stats.controls().items(), 0);
    assert_eq!(stats.visual().items(), 0);
    assert_eq!(stats.in_flight().items(), 0);
    assert_eq!(spine.renderer.stats().items(), 0);
    assert_eq!(spine.renderer.stats().accounted_bytes(), 0);
    assert!(!spine.renderer.stats().has_pending_control());
    spine.assert_bounds();
}
