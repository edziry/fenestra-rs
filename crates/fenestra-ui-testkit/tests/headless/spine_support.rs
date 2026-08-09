#![allow(dead_code)]

use fenestra_ui_runtime::prototype::{
    CommittedRuntimeSnapshot, FragmentId, FrameWork, NodeId, QueueCapacity, QueueStats,
    RendererEpoch, ScheduledCommit, SchedulerAction, SchedulerTick, UiScheduler, UiTransaction,
};
use fenestra_ui_testkit::prototype::{
    FakePlatformV1, FakeRendererCapacityV1, FakeRendererModeV1, FakeRendererOfferOutcomeV1,
    FakeRendererV1, HeadlessFixtureV1, HeadlessOracleV1, NodePathV1, SemanticOperationV1,
    headless_frame_resource_v1,
};

use crate::fixture_support::{self, fragment_id, node_id};
use crate::platform_support;

pub const RENDERER_CAPACITY: FakeRendererCapacityV1 = FakeRendererCapacityV1::new(2, 192, 8);

pub type StableNodes = [(NodePathV1, NodeId); 4];

pub struct Spine {
    pub fixture: HeadlessFixtureV1,
    pub oracle: HeadlessOracleV1,
    pub scheduler: UiScheduler,
    pub platform: FakePlatformV1,
    pub renderer: FakeRendererV1,
}

impl Spine {
    pub fn new() -> Self {
        let fixture = HeadlessFixtureV1::build().expect("registered fixture should validate");
        let oracle = HeadlessOracleV1::new(&fixture).expect("headless oracle should initialize");
        let scheduler = platform_support::scheduler(&fixture);
        Self {
            fixture,
            oracle,
            scheduler,
            platform: FakePlatformV1::new(),
            renderer: FakeRendererV1::new(RendererEpoch::new(0), RENDERER_CAPACITY),
        }
    }

    pub fn assert_projection(&self, generation: u64) -> CommittedRuntimeSnapshot {
        let snapshot = self.scheduler.committed();
        assert_eq!(snapshot.generation().get(), generation);
        fixture_support::assert_oracle_matches(&self.fixture, &self.oracle, &snapshot);
        self.assert_bounds();
        snapshot
    }

    pub fn apply_oracle(&mut self, operation: &SemanticOperationV1) {
        self.oracle
            .apply_operation(operation)
            .expect("script operation should update desired state");
    }

    pub fn commit_operation(
        &mut self,
        operation: &SemanticOperationV1,
        tick: u64,
        generation: u64,
    ) -> ScheduledCommit {
        let before = self.scheduler.committed();
        let mut transaction = self.scheduler.begin_transaction();
        stage_operation(&mut transaction, &before, operation);
        self.apply_oracle(operation);
        let commit = self
            .scheduler
            .commit(transaction, SchedulerTick::new(tick))
            .expect("script operation should publish");
        assert_eq!(commit.generation().get(), generation);
        assert_eq!(commit.mutation_count(), 1);
        self.assert_projection(generation);
        commit
    }

    pub fn next_action(&mut self, tick: u64) -> Option<SchedulerAction> {
        let action = self
            .scheduler
            .next_action(SchedulerTick::new(tick))
            .expect("script scheduler action should advance");
        self.assert_bounds();
        action
    }

    pub fn take_offer(&mut self, tick: u64) -> FrameWork {
        let Some(SchedulerAction::OfferFrame(frame)) = self.next_action(tick) else {
            panic!("frame-ready should make one offer eligible");
        };
        frame
    }

    pub fn offer(
        &mut self,
        frame: FrameWork,
        mode: FakeRendererModeV1,
        tick: u64,
    ) -> FakeRendererOfferOutcomeV1 {
        let resource = headless_frame_resource_v1(&frame)
            .expect("headless frame should derive its generation resource");
        assert_eq!(resource.id().get(), frame.generation().get());
        assert_eq!(resource.synthetic_bytes(), 64);
        let outcome = self
            .renderer
            .offer(
                &mut self.scheduler,
                frame,
                std::slice::from_ref(&resource),
                mode,
                SchedulerTick::new(tick),
            )
            .expect("registered headless renderer action should succeed");
        self.assert_bounds();
        outcome
    }

    pub fn assert_bounds(&self) {
        let stats = self.scheduler.stats();
        let capacity = self.scheduler.capacity();
        assert_queue_bound(stats.deferred(), capacity.deferred());
        assert_queue_bound(stats.controls(), capacity.controls());
        assert_queue_bound(stats.visual(), capacity.visual());
        assert_queue_bound(stats.in_flight(), capacity.in_flight());
        assert_eq!(
            stats.deferred().accounted_bytes(),
            stats.deferred().items() * 80
        );
        assert_eq!(
            stats.controls().accounted_bytes(),
            stats.controls().items() * 32
        );
        assert_eq!(
            stats.visual().accounted_bytes(),
            stats.visual().items() * 40
        );
        assert_eq!(
            stats.in_flight().accounted_bytes(),
            stats.in_flight().items() * 40
        );
        let renderer = self.renderer.stats();
        assert!(renderer.items() <= RENDERER_CAPACITY.max_items());
        assert!(renderer.accounted_bytes() <= RENDERER_CAPACITY.max_bytes());
        assert_eq!(renderer.accounted_bytes(), renderer.items() * 96);
    }
}

fn stage_operation(
    transaction: &mut UiTransaction,
    snapshot: &CommittedRuntimeSnapshot,
    operation: &SemanticOperationV1,
) {
    match operation {
        SemanticOperationV1::SetProperty {
            node,
            property,
            value,
        } => transaction
            .set_property(node_id(snapshot, node), *property, value.clone())
            .expect("direct script operation should stage"),
        SemanticOperationV1::InsertKeyed {
            fragment,
            key,
            final_index,
        } => transaction
            .insert_keyed(
                fragment_id(snapshot, fragment),
                *key,
                usize::try_from(*final_index).expect("fixture index should fit usize"),
            )
            .expect("insert script operation should stage"),
        SemanticOperationV1::MoveKeyed {
            fragment,
            key,
            final_index,
        } => transaction
            .move_keyed(
                fragment_id(snapshot, fragment),
                *key,
                usize::try_from(*final_index).expect("fixture index should fit usize"),
            )
            .expect("move script operation should stage"),
        SemanticOperationV1::UpdateKeyed {
            fragment,
            key,
            property,
            value,
        } => transaction
            .update_keyed(
                fragment_id(snapshot, fragment),
                *key,
                *property,
                value.clone(),
            )
            .expect("keyed script update should stage"),
        SemanticOperationV1::RemoveKeyed { fragment, key } => transaction
            .remove_keyed(fragment_id(snapshot, fragment), *key)
            .expect("remove script operation should stage"),
    }
}

fn assert_queue_bound(stats: QueueStats, capacity: QueueCapacity) {
    assert!(stats.items() <= capacity.max_items());
    assert!(stats.accounted_bytes() <= capacity.max_bytes());
    if stats.items() == 0 {
        assert_eq!(stats.accounted_bytes(), 0);
        assert_eq!(stats.earliest_tick(), None);
        assert_eq!(stats.latest_tick(), None);
    } else {
        assert!(stats.earliest_tick().is_some());
        assert!(stats.latest_tick().is_some());
    }
}

pub fn stable_ids(snapshot: &CommittedRuntimeSnapshot, paths: &[(NodePathV1, NodeId)]) {
    for (path, expected) in paths {
        assert_eq!(node_id(snapshot, path), *expected);
    }
}

pub fn keyed_fragment(snapshot: &CommittedRuntimeSnapshot) -> FragmentId {
    fragment_id(snapshot, &fixture_support::items_path())
}
