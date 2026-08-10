mod support;

use fenestra_ui_layout::prototype::{
    LayoutErrorLocationV1, LayoutInputErrorKindV1, LayoutLimitKindV1, LayoutLimitsV1,
};

use support::{GENEROUS_LIMITS, VIEWPORT, assert_invalid, assert_valid, input_node, node, root};

#[test]
fn empty_input_fails_without_invoking_the_engine() {
    assert_invalid(
        &[],
        VIEWPORT,
        GENEROUS_LIMITS,
        LayoutInputErrorKindV1::EmptyInput,
        LayoutErrorLocationV1::Input,
    );
}

#[test]
fn root_key_precedes_root_parent_validation() {
    assert_invalid(
        &[node(3, Some(9))],
        VIEWPORT,
        GENEROUS_LIMITS,
        LayoutInputErrorKindV1::InvalidRootKey,
        input_node(0),
    );
    assert_invalid(
        &[node(0, Some(9))],
        VIEWPORT,
        GENEROUS_LIMITS,
        LayoutInputErrorKindV1::RootHasParent,
        input_node(0),
    );
}

#[test]
fn later_node_shape_checks_follow_field_order() {
    let cases = [
        (
            vec![root(), node(2, None)],
            LayoutInputErrorKindV1::NonDenseKey,
            1,
        ),
        (
            vec![root(), node(1, None)],
            LayoutInputErrorKindV1::MissingParent,
            1,
        ),
        (
            vec![root(), node(1, Some(9))],
            LayoutInputErrorKindV1::MissingParent,
            1,
        ),
        (
            vec![root(), node(1, Some(1))],
            LayoutInputErrorKindV1::ForwardParent,
            1,
        ),
        (
            vec![root(), node(1, Some(2)), node(2, Some(0))],
            LayoutInputErrorKindV1::ForwardParent,
            1,
        ),
        (
            vec![root(), node(1, Some(0)), node(2, Some(0)), node(3, Some(1))],
            LayoutInputErrorKindV1::InvalidPreorder,
            3,
        ),
    ];

    for (nodes, expected, index) in cases {
        assert_invalid(
            &nodes,
            VIEWPORT,
            GENEROUS_LIMITS,
            expected,
            input_node(index),
        );
    }
}

#[test]
fn valid_authored_preorder_accepts_nested_and_sibling_subtrees() {
    let nodes = [
        root(),
        node(1, Some(0)),
        node(2, Some(1)),
        node(3, Some(1)),
        node(4, Some(0)),
        node(5, Some(4)),
    ];

    assert_valid(&nodes, VIEWPORT, LayoutLimitsV1::new(6, 3, 2));
}

#[test]
fn node_capacity_is_inclusive_and_rejects_one_over_first() {
    let nodes = [root(), node(1, Some(0)), node(2, Some(0))];
    assert_valid(&nodes, VIEWPORT, LayoutLimitsV1::new(3, 2, 2));
    assert_invalid(
        &nodes,
        VIEWPORT,
        LayoutLimitsV1::new(2, 64, 64),
        LayoutInputErrorKindV1::LimitExceeded(LayoutLimitKindV1::Nodes),
        LayoutErrorLocationV1::Input,
    );
}

#[test]
fn root_depth_one_is_inclusive() {
    assert_valid(&[root()], VIEWPORT, LayoutLimitsV1::new(1, 1, 0));
}

#[test]
fn depth_capacity_is_inclusive_and_reports_first_deep_node() {
    let nodes = [root(), node(1, Some(0)), node(2, Some(1))];
    assert_valid(&nodes, VIEWPORT, LayoutLimitsV1::new(3, 3, 1));
    assert_invalid(
        &nodes,
        VIEWPORT,
        LayoutLimitsV1::new(3, 2, 2),
        LayoutInputErrorKindV1::LimitExceeded(LayoutLimitKindV1::Depth),
        input_node(2),
    );
}

#[test]
fn child_capacity_is_inclusive_and_reports_the_first_parent() {
    let nodes = [root(), node(1, Some(0)), node(2, Some(0))];
    assert_valid(&nodes, VIEWPORT, LayoutLimitsV1::new(3, 2, 2));
    assert_invalid(
        &nodes,
        VIEWPORT,
        LayoutLimitsV1::new(3, 3, 1),
        LayoutInputErrorKindV1::LimitExceeded(LayoutLimitKindV1::ChildrenPerNode),
        input_node(0),
    );
}
