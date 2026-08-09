use fenestra_ui_ir::prototype::{InvalidationClass, InvalidationSet};

use super::{
    assert_trace_mismatch, directed_parts, identity_before_transaction, rejection_like,
    shaped_event, with_comparison,
};
use crate::case::TransactionIdV1;
use crate::fixture::RuntimeOracleFixtureV1;
use crate::trace::{LogicalTraceV1, TraceComparisonV1, TraceOutcomeV1, TraceTerminationV1};

#[test]
fn terminal_prefixes_do_not_require_successful_case_coverage() {
    let (case, replay_config, fault, _identity, events, max_bytes) = directed_parts();
    let fixture = RuntimeOracleFixtureV1::build().expect("fixture should validate");
    let identity_before_two = identity_before_transaction(&fixture, &case, TransactionIdV1::new(2));
    let identity_before_one = identity_before_transaction(&fixture, &case, TransactionIdV1::new(1));

    let mut rejected_events = events[..3].to_vec();
    rejected_events[2] = rejection_like(&events[2]);
    let rejected = LogicalTraceV1::build(
        case.clone(),
        replay_config,
        fault,
        identity_before_two,
        rejected_events,
        max_bytes,
    )
    .expect("a terminal rejection may end before the case does");
    assert!(matches!(
        rejected.termination(),
        TraceTerminationV1::Rejected(_)
    ));
    assert_eq!(rejected.events().len(), 3);
    assert_eq!(rejected.report().verified_step_count(), 2);
    assert_eq!(rejected.report().publication_count(), 1);
    assert_eq!(rejected.report().noop_count(), 1);
    assert_eq!(rejected.report().final_generation(), 1);
    assert_eq!(rejected.report().identity(), identity_before_two);

    let mut mismatched_events = events[..3].to_vec();
    mismatched_events[2] = with_comparison(&events[2], TraceComparisonV1::Mismatch);
    let mismatched = LogicalTraceV1::build(
        case.clone(),
        replay_config,
        fault,
        identity_before_two,
        mismatched_events,
        max_bytes,
    )
    .expect("a terminal commit mismatch may end before the case does");
    assert_eq!(mismatched.termination(), TraceTerminationV1::Mismatch);
    assert_eq!(mismatched.report().verified_step_count(), 2);
    assert_eq!(mismatched.report().publication_count(), 2);
    assert_eq!(mismatched.report().noop_count(), 1);
    assert_eq!(mismatched.report().final_generation(), 2);
    assert_eq!(mismatched.report().identity(), identity_before_two);

    let mut noop_events = events[..2].to_vec();
    noop_events[1] = with_comparison(&events[1], TraceComparisonV1::Mismatch);
    let noop_mismatch = LogicalTraceV1::build(
        case,
        replay_config,
        fault,
        identity_before_one,
        noop_events,
        max_bytes,
    )
    .expect("a terminal no-op mismatch is representable");
    assert_eq!(noop_mismatch.termination(), TraceTerminationV1::Mismatch);
    assert_eq!(noop_mismatch.report().verified_step_count(), 1);
    assert_eq!(noop_mismatch.report().publication_count(), 1);
    assert_eq!(noop_mismatch.report().noop_count(), 1);
    assert_eq!(noop_mismatch.report().final_generation(), 1);
    assert_eq!(noop_mismatch.report().identity(), identity_before_one);
}

#[test]
fn each_outcome_shape_is_validated_independently() {
    let (case, replay_config, fault, identity, events, max_bytes) = directed_parts();
    let paint = InvalidationSet::from_class(InvalidationClass::Paint);

    let mut empty_invalidation_commit = events.clone();
    empty_invalidation_commit[7] = shaped_event(
        TraceOutcomeV1::Commit,
        7,
        1,
        InvalidationSet::NONE,
        TraceComparisonV1::Mismatch,
    );
    LogicalTraceV1::build(
        case.clone(),
        replay_config,
        fault,
        identity,
        empty_invalidation_commit,
        max_bytes,
    )
    .expect("invalidation is an observation and may be empty for commit");

    let invalid = [
        shaped_event(
            TraceOutcomeV1::Commit,
            7,
            0,
            paint,
            TraceComparisonV1::Match,
        ),
        shaped_event(
            TraceOutcomeV1::Noop,
            7,
            0,
            InvalidationSet::NONE,
            TraceComparisonV1::Match,
        ),
        shaped_event(
            TraceOutcomeV1::Noop,
            6,
            1,
            InvalidationSet::NONE,
            TraceComparisonV1::Match,
        ),
        shaped_event(
            TraceOutcomeV1::Reject(crate::trace::CandidateRejectionV1::CapacityOperations),
            6,
            1,
            InvalidationSet::NONE,
            TraceComparisonV1::Mismatch,
        ),
        shaped_event(
            TraceOutcomeV1::Reject(crate::trace::CandidateRejectionV1::CapacityOperations),
            6,
            0,
            paint,
            TraceComparisonV1::Mismatch,
        ),
    ];
    for terminal in invalid {
        let mut invalid_events = events.clone();
        invalid_events[7] = terminal;
        assert_trace_mismatch(
            &case,
            replay_config,
            fault,
            identity,
            invalid_events,
            max_bytes,
        );
    }
}
