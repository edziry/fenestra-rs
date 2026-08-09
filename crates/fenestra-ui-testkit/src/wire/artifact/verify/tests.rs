use super::verify_fault_free_result_v1;
use crate::case::{OperationIdV1, TransactionIdV1};
use crate::error::{HarnessError, HarnessErrorKind};
use crate::wire::error::ArtifactVerificationErrorKind;

#[test]
fn fault_free_replay_guard_preserves_the_closed_error_and_location() {
    let transaction = TransactionIdV1::new(2);
    let operation = OperationIdV1::new(4);
    let replay = Err::<(), _>(
        HarnessError::new(HarnessErrorKind::StateMismatch).at_operation(transaction, operation),
    );

    let error = verify_fault_free_result_v1(replay)
        .expect_err("a fault-free replay regression should fail verification");
    assert_eq!(
        error.kind(),
        ArtifactVerificationErrorKind::FaultFreeReplayFailed
    );
    assert_eq!(error.transaction(), Some(transaction));
    assert_eq!(error.operation(), Some(operation));
}
