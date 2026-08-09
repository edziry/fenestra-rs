use super::support::{CANONICAL_TRACE_EVENT, assert_decode_error, replace_once};
use super::trace_fixture::with_trace;
use crate::wire::error::ArtifactDecodeErrorKind;

#[test]
fn trace_sequence_is_dense_from_zero() {
    let event = CANONICAL_TRACE_EVENT.replacen("event|0|", "event|1|", 1);
    let input = with_trace(&[event]);

    assert_decode_error(&input, ArtifactDecodeErrorKind::OrderingViolation, Some(37));
}

#[test]
fn trace_transaction_matches_the_successive_minimized_transaction() {
    let event = CANONICAL_TRACE_EVENT.replacen("event|0|2|", "event|0|3|", 1);

    assert_trace_reference(&event);
}

#[test]
fn trace_operations_match_the_complete_minimized_transaction() {
    let event = CANONICAL_TRACE_EVENT.replacen("|3,4|", "|3,5|", 1);

    assert_trace_reference(&event);
}

#[test]
fn trace_reference_precedes_an_earlier_illegal_fingerprint() {
    let event = CANONICAL_TRACE_EVENT.replacen("event|0|2|", "event|0|3|", 1);
    let trace_reference = with_trace(&[event]);
    let input = replace_once(
        &trace_reference,
        "failure|original|2|-|state-mismatch|fragment:root/r:1|keyed-order|keys:9,7,8|keys:7,8,9",
        "failure|original|2|-|state-mismatch|node:root|fragment-binding|binding:present|binding:absent",
    );

    assert_decode_error(&input, ArtifactDecodeErrorKind::InvalidReference, Some(37));
}

fn assert_trace_reference(event: &str) {
    let input = with_trace(&[event.to_owned()]);
    assert_decode_error(&input, ArtifactDecodeErrorKind::InvalidReference, Some(37));
}
