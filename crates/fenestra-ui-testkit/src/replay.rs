use fenestra_ui_runtime::prototype::{
    CommitReceipt, CommittedRuntimeSnapshot, RuntimeInitializationError, TransactionError,
    UiRuntime,
};

use crate::case::{
    GeneratedCaseV1, OperationIdV1, REGISTERED_FIXTURE_REVISION_V1, TransactionIdV1,
};
use crate::desired::DesiredStateV1;
use crate::error::{HarnessError, HarnessErrorKind, HarnessLimitKind};
use crate::fixture::RuntimeOracleFixtureV1;
use crate::identity::{IdentityLedgerV1, IdentitySummaryV1};
use crate::model::clean_rebuild_v1;
use crate::observe::observe_snapshot_indexed_v1;
use crate::resolve::ResolvedBaseV1;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub(crate) struct CommitShapeV1 {
    receipt_empty: bool,
    same_state: bool,
    before_generation: u64,
    after_generation: u64,
    receipt_generation: u64,
    mutation_count: usize,
    invalidation_empty: bool,
}

impl CommitShapeV1 {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        receipt_empty: bool,
        same_state: bool,
        before_generation: u64,
        after_generation: u64,
        receipt_generation: u64,
        mutation_count: usize,
        invalidation_empty: bool,
    ) -> Self {
        Self {
            receipt_empty,
            same_state,
            before_generation,
            after_generation,
            receipt_generation,
            mutation_count,
            invalidation_empty,
        }
    }

    fn observe(
        before: &CommittedRuntimeSnapshot,
        after: &CommittedRuntimeSnapshot,
        receipt: &CommitReceipt,
    ) -> Self {
        Self::new(
            receipt.is_empty(),
            before.shares_state_with(after),
            before.generation().get(),
            after.generation().get(),
            receipt.generation().get(),
            receipt.mutations().count(),
            receipt.invalidation().is_empty(),
        )
    }
}

pub(crate) fn verify_commit_shape(shape: CommitShapeV1) -> Result<bool, HarnessError> {
    if shape.receipt_empty {
        if !shape.same_state
            || shape.after_generation != shape.before_generation
            || shape.receipt_generation != shape.after_generation
            || shape.mutation_count != 0
            || !shape.invalidation_empty
        {
            return Err(trace_error());
        }
        return Ok(false);
    }

    let next_generation = shape
        .before_generation
        .checked_add(1)
        .ok_or_else(trace_error)?;
    if shape.same_state
        || shape.after_generation != next_generation
        || shape.receipt_generation != shape.after_generation
        || shape.mutation_count == 0
        || shape.invalidation_empty
    {
        return Err(trace_error());
    }
    Ok(true)
}

/// Scalar, physical-identity-free result of one complete V1 replay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReplayReportV1 {
    transaction_count: u32,
    operation_count: usize,
    verified_step_count: u32,
    publication_count: u32,
    noop_count: u32,
    final_generation: u64,
    identity: IdentitySummaryV1,
}

impl ReplayReportV1 {
    /// Returns the number of transactions supplied by the exact case.
    #[must_use]
    pub const fn transaction_count(self) -> u32 {
        self.transaction_count
    }

    /// Returns the number of operations supplied by the exact case.
    #[must_use]
    pub const fn operation_count(self) -> usize {
        self.operation_count
    }

    /// Returns transactions fully checked before and after candidate commit.
    #[must_use]
    pub const fn verified_step_count(self) -> u32 {
        self.verified_step_count
    }

    /// Returns nonempty logical publications observed during replay.
    #[must_use]
    pub const fn publication_count(self) -> u32 {
        self.publication_count
    }

    /// Returns true no-op candidate commits observed during replay.
    #[must_use]
    pub const fn noop_count(self) -> u32 {
        self.noop_count
    }

    /// Returns the final logical runtime generation.
    #[must_use]
    pub const fn final_generation(self) -> u64 {
        self.final_generation
    }

    /// Returns aggregated transient identity checks.
    #[must_use]
    pub const fn identity(self) -> IdentitySummaryV1 {
        self.identity
    }
}

/// Replays one exact semantic case and compares every candidate transaction.
pub fn replay_case_v1(
    fixture: &RuntimeOracleFixtureV1,
    case: &GeneratedCaseV1,
) -> Result<ReplayReportV1, HarnessError> {
    let (transaction_count, operation_count) = validate_case(fixture, case)?;
    let limits = fixture.harness_limits();
    let mut desired = DesiredStateV1::from_construction(fixture.construction(), limits)?;
    let mut runtime = UiRuntime::new(
        fixture.construction().clone(),
        fixture.replay_config().runtime_capacity(),
    )
    .map_err(initialization_error)?;
    let mut ledger = IdentityLedgerV1::new();

    {
        let initial_snapshot = runtime.committed();
        let expected = clean_rebuild_v1(fixture.construction(), &desired, limits)?;
        let observed =
            observe_snapshot_indexed_v1(fixture.construction(), &initial_snapshot, limits)?;
        if observed.normalized() != &expected {
            return Err(state_error());
        }
        ledger.record_alias_free_snapshot()?;
    }

    let mut verified_step_count = 0_u32;
    let mut publication_count = 0_u32;
    let mut noop_count = 0_u32;
    for transaction in case.transactions() {
        let transaction_id = transaction.id();
        let base_snapshot = runtime.committed();
        let expected_before = clean_rebuild_v1(fixture.construction(), &desired, limits)
            .map_err(|error| error.at_transaction(transaction_id))?;
        let observed_before =
            observe_snapshot_indexed_v1(fixture.construction(), &base_snapshot, limits)
                .map_err(|error| error.at_transaction(transaction_id))?;
        if observed_before.normalized() != &expected_before {
            return Err(state_error().at_transaction(transaction_id));
        }

        let mut draft = desired.clone();
        let mut candidate = runtime.begin_transaction();
        let mut staged_ids = Vec::with_capacity(transaction.operations().len());
        {
            let resolved = ResolvedBaseV1::new(observed_before.identities(), &desired);
            for operation in transaction.operations() {
                let resolved_operation = resolved.resolve(transaction_id, operation, &draft)?;
                draft
                    .apply_operation(operation.operation(), limits)
                    .map_err(|error| error.at_operation(transaction_id, operation.id()))?;
                resolved_operation.stage(&mut candidate).map_err(|_| {
                    HarnessError::new(HarnessErrorKind::UnexpectedCandidateRejection)
                        .at_operation(transaction_id, operation.id())
                })?;
                staged_ids.push(operation.id());
            }
        }

        let receipt = runtime
            .commit(candidate)
            .map_err(|error| commit_error(error, transaction_id, &staged_ids))?;
        let after_snapshot = runtime.committed();
        let commit_shape = CommitShapeV1::observe(&base_snapshot, &after_snapshot, &receipt);
        let expected_after = clean_rebuild_v1(fixture.construction(), &draft, limits)
            .map_err(|error| error.at_transaction(transaction_id))?;
        let observed_after =
            observe_snapshot_indexed_v1(fixture.construction(), &after_snapshot, limits)
                .map_err(|error| error.at_transaction(transaction_id))?;
        if observed_after.normalized() != &expected_after {
            return Err(state_error().at_transaction(transaction_id));
        }
        ledger
            .verify_transition(
                observed_before.identities(),
                &desired,
                observed_after.identities(),
                &draft,
                &after_snapshot,
            )
            .map_err(|error| error.at_transaction(transaction_id))?;
        let published = verify_commit_shape(commit_shape)
            .map_err(|error| error.at_transaction(transaction_id))?;
        if published {
            increment(&mut publication_count)?;
        } else {
            increment(&mut noop_count)?;
        }
        increment(&mut verified_step_count)?;
        desired = draft;

        drop(observed_before);
        drop(observed_after);
        drop(base_snapshot);
        drop(after_snapshot);
        drop(receipt);
    }

    let final_generation = runtime.committed().generation().get();
    Ok(ReplayReportV1 {
        transaction_count,
        operation_count,
        verified_step_count,
        publication_count,
        noop_count,
        final_generation,
        identity: ledger.summary(),
    })
}

fn validate_case(
    fixture: &RuntimeOracleFixtureV1,
    case: &GeneratedCaseV1,
) -> Result<(u32, usize), HarnessError> {
    if case.fixture_revision() != REGISTERED_FIXTURE_REVISION_V1 {
        return Err(HarnessError::new(HarnessErrorKind::UnsupportedVersion));
    }
    let limits = fixture.harness_limits();
    if case.transactions().len() > limits.transactions() {
        return Err(HarnessError::limit(HarnessLimitKind::Transactions));
    }
    let mut operation_count = 0_usize;
    for transaction in case.transactions() {
        if transaction.operations().len() > limits.operations_per_transaction() {
            return Err(
                HarnessError::limit(HarnessLimitKind::OperationsPerTransaction)
                    .at_transaction(transaction.id()),
            );
        }
        operation_count = operation_count
            .checked_add(transaction.operations().len())
            .ok_or_else(arithmetic_error)?;
    }
    if operation_count > limits.operations() {
        return Err(HarnessError::limit(HarnessLimitKind::Operations));
    }
    for transaction in case.transactions() {
        if transaction.operations().is_empty() {
            return Err(HarnessError::new(HarnessErrorKind::InvalidOperation)
                .at_transaction(transaction.id()));
        }
    }
    let transaction_count =
        u32::try_from(case.transactions().len()).map_err(|_| arithmetic_error())?;
    Ok((transaction_count, operation_count))
}

fn initialization_error(_: RuntimeInitializationError) -> HarnessError {
    HarnessError::new(HarnessErrorKind::RuntimeInitialization)
}

fn commit_error(
    error: TransactionError,
    transaction: TransactionIdV1,
    staged: &[OperationIdV1],
) -> HarnessError {
    let mapped = HarnessError::new(HarnessErrorKind::UnexpectedCandidateRejection);
    match error.operation_index() {
        None => mapped.at_transaction(transaction),
        Some(index) => staged.get(index).copied().map_or_else(
            || trace_error().at_transaction(transaction),
            |operation| mapped.at_operation(transaction, operation),
        ),
    }
}

fn increment(value: &mut u32) -> Result<(), HarnessError> {
    *value = value.checked_add(1).ok_or_else(arithmetic_error)?;
    Ok(())
}

fn state_error() -> HarnessError {
    HarnessError::new(HarnessErrorKind::StateMismatch)
}

fn trace_error() -> HarnessError {
    HarnessError::new(HarnessErrorKind::TraceMismatch)
}

fn arithmetic_error() -> HarnessError {
    HarnessError::new(HarnessErrorKind::ArithmeticExhausted)
}
