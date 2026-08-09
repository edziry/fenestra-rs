use fenestra_ui_ir::prototype::StructuralRegionId;
use fenestra_ui_runtime::prototype::UiRuntime;
use fenestra_ui_testkit::prototype::{
    DesiredStateV1, FragmentPathV1, NodePathV1, RuntimeOracleFixtureV1, clean_rebuild_v1,
    observe_snapshot_v1,
};

#[test]
fn initial_clean_state_matches_public_snapshot() {
    let fixture = RuntimeOracleFixtureV1::build().expect("fixture should validate");
    let desired =
        DesiredStateV1::from_construction(fixture.construction(), fixture.harness_limits())
            .expect("initial desired state should fit");
    let expected = clean_rebuild_v1(fixture.construction(), &desired, fixture.harness_limits())
        .expect("clean state should rebuild");

    let runtime = UiRuntime::new(
        fixture.construction().clone(),
        fixture.replay_config().runtime_capacity(),
    )
    .expect("fixture should initialize");
    let observed = observe_snapshot_v1(
        fixture.construction(),
        &runtime.committed(),
        fixture.harness_limits(),
    )
    .expect("snapshot should normalize");

    assert_eq!(observed, expected);
    assert_eq!(expected.node_count(), 9);
    assert_eq!(expected.fragment_count(), 4);
    assert_eq!(expected.property_slot_count(), 14);
}

#[test]
fn semantic_paths_distinguish_adjacent_and_nested_fragments() {
    let fixture = RuntimeOracleFixtureV1::build().expect("fixture should validate");
    let desired =
        DesiredStateV1::from_construction(fixture.construction(), fixture.harness_limits())
            .expect("initial desired state should fit");
    let expected = clean_rebuild_v1(fixture.construction(), &desired, fixture.harness_limits())
        .expect("clean state should rebuild");

    let root = NodePathV1::root();
    let primary = FragmentPathV1::new(root.clone(), 1);
    let secondary = FragmentPathV1::new(root.clone(), 2);
    let primary_member = root.clone().member(1, 7);
    let secondary_member = root.member(2, 7);
    let nested = FragmentPathV1::new(primary_member.clone(), 1);

    assert_ne!(primary, secondary);
    assert_ne!(primary_member, secondary_member);
    assert!(expected.contains_fragment(&primary));
    assert!(expected.contains_fragment(&secondary));
    assert!(expected.contains_fragment(&nested));
    assert!(expected.contains_node(&primary_member));
    assert!(expected.contains_node(&secondary_member));

    let runtime = UiRuntime::new(
        fixture.construction().clone(),
        fixture.replay_config().runtime_capacity(),
    )
    .expect("fixture should initialize");
    let snapshot = runtime.committed();
    let primary_id = snapshot
        .fragment(snapshot.root(), StructuralRegionId::new(0))
        .expect("primary fragment should resolve");
    let secondary_id = snapshot
        .fragment(snapshot.root(), StructuralRegionId::new(2))
        .expect("secondary fragment should resolve");
    assert_ne!(primary_id, secondary_id);
}
