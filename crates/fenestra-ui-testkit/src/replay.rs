use fenestra_ui_runtime::prototype::{RuntimeInitializationError, TransactionError, UiRuntime};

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
use crate::trace::{LogicalTraceV1, TraceComparisonV1, TraceEventV1, TraceOutcomeV1};

mod commit;
#[cfg(test)]
mod tests;

use commit::{CommitShapeV1, verify_commit_shape};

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

struct ReplayRunV1 {
    report: ReplayReportV1,
    events: Vec<TraceEventV1>,
}

impl ReplayReportV1 {
    pub(crate) const fn new(
        transaction_count: u32,
        operation_count: usize,
        verified_step_count: u32,
        publication_count: u32,
        noop_count: u32,
        final_generation: u64,
        identity: IdentitySummaryV1,
    ) -> Self {
        Self {
            transaction_count,
            operation_count,
            verified_step_count,
            publication_count,
            noop_count,
            final_generation,
            identity,
        }
    }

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
    run_case_v1(fixture, case).map(|run| run.report)
}

/// Replays one exact case and retains its bounded canonical logical trace.
pub fn replay_case_with_trace_v1(
    fixture: &RuntimeOracleFixtureV1,
    case: &GeneratedCaseV1,
) -> Result<LogicalTraceV1, HarnessError> {
    let run = run_case_v1(fixture, case)?;
    LogicalTraceV1::build(
        case.clone(),
        fixture.replay_config(),
        None,
        run.report.identity(),
        run.events,
        fixture.harness_limits().trace_bytes(),
    )
}

fn run_case_v1(
    fixture: &RuntimeOracleFixtureV1,
    case: &GeneratedCaseV1,
) -> Result<ReplayRunV1, HarnessError> {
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
    let mut events = Vec::with_capacity(case.transactions().len());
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
        let outcome = if published {
            TraceOutcomeV1::Commit
        } else {
            TraceOutcomeV1::Noop
        };
        if published {
            increment(&mut publication_count)?;
        } else {
            increment(&mut noop_count)?;
        }
        let operation_ids = transaction
            .operations()
            .iter()
            .map(|operation| operation.id())
            .collect();
        let event = TraceEventV1::new(
            verified_step_count,
            transaction_id,
            operation_ids,
            commit_shape.before_generation(),
            commit_shape.after_generation(),
            outcome,
            commit_shape.mutation_count(),
            commit_shape.invalidation(),
            TraceComparisonV1::Match,
        )
        .map_err(|error| error.at_transaction(transaction_id))?;
        events.push(event);
        increment(&mut verified_step_count)?;
        desired = draft;

        drop(observed_before);
        drop(observed_after);
        drop(base_snapshot);
        drop(after_snapshot);
        drop(receipt);
    }

    let final_generation = runtime.committed().generation().get();
    Ok(ReplayRunV1 {
        report: ReplayReportV1 {
            transaction_count,
            operation_count,
            verified_step_count,
            publication_count,
            noop_count,
            final_generation,
            identity: ledger.summary(),
        },
        events,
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
