use std::fmt::{self, Write as _};

use fenestra_ui_ir::prototype::{InvalidationClass, InvalidationSet};

use crate::case::{GeneratedCaseV1, OperationIdV1, TransactionIdV1};
use crate::error::{HarnessError, HarnessLimitKind};
use crate::replay::ReplayReportV1;

const TRANSIENT_TRACE_BYTES_V1: usize = 262_144;

#[cfg(test)]
mod tests;

/// Closed candidate rejection taxonomy retained by logical trace V1.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CandidateRejectionV1 {
    /// The staged-operation capacity was exceeded.
    CapacityOperations,
    /// The structural-change capacity was exceeded.
    CapacityStructural,
    /// The live-node capacity was exceeded.
    CapacityLiveNodes,
    /// The live-fragment capacity was exceeded.
    CapacityLiveFragments,
    /// The live-property capacity was exceeded.
    CapacityLiveProperties,
    /// The retained-generation capacity was exceeded.
    CapacityRetainedGenerations,
    /// The candidate no longer targeted the committed base.
    StaleBase,
    /// A target node was absent or stale.
    MissingNode,
    /// A target fragment was absent or stale.
    MissingFragment,
    /// A keyed member was absent.
    MissingKey,
    /// A keyed member already existed.
    DuplicateKey,
    /// A component did not declare the target property.
    UnknownProperty,
    /// A property value had the wrong closed type.
    PropertyTypeMismatch,
    /// A keyed destination index was outside its final range.
    IndexOutOfBounds,
    /// The logical runtime generation could not advance.
    GenerationExhausted,
    /// The candidate violated a runtime invariant.
    InvariantViolation,
}

impl CandidateRejectionV1 {
    /// Returns the canonical V1 rejection word.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::CapacityOperations => "capacity-operations",
            Self::CapacityStructural => "capacity-structural",
            Self::CapacityLiveNodes => "capacity-live-nodes",
            Self::CapacityLiveFragments => "capacity-live-fragments",
            Self::CapacityLiveProperties => "capacity-live-properties",
            Self::CapacityRetainedGenerations => "capacity-retained-generations",
            Self::StaleBase => "stale-base",
            Self::MissingNode => "missing-node",
            Self::MissingFragment => "missing-fragment",
            Self::MissingKey => "missing-key",
            Self::DuplicateKey => "duplicate-key",
            Self::UnknownProperty => "unknown-property",
            Self::PropertyTypeMismatch => "property-type-mismatch",
            Self::IndexOutOfBounds => "index-out-of-bounds",
            Self::GenerationExhausted => "generation-exhausted",
            Self::InvariantViolation => "invariant-violation",
        }
    }
}

/// Candidate outcome recorded for one logical transaction event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TraceOutcomeV1 {
    /// A nonempty transaction published one generation.
    Commit,
    /// An accepted transaction produced no logical change.
    Noop,
    /// The candidate rejected the transaction with a closed reason.
    Reject(CandidateRejectionV1),
}

/// Oracle comparison result recorded for one logical transaction event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TraceComparisonV1 {
    /// Clean reconstruction and candidate observation agreed.
    Match,
    /// The transaction produced the terminal oracle mismatch.
    Mismatch,
}

/// One physical-identity-free logical replay event.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TraceEventV1 {
    sequence: u32,
    transaction: TransactionIdV1,
    operations: Vec<OperationIdV1>,
    before_generation: u64,
    after_generation: u64,
    outcome: TraceOutcomeV1,
    mutation_count: u32,
    invalidation: InvalidationSet,
    comparison: TraceComparisonV1,
}

impl TraceEventV1 {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        sequence: u32,
        transaction: TransactionIdV1,
        operations: Vec<OperationIdV1>,
        before_generation: u64,
        after_generation: u64,
        outcome: TraceOutcomeV1,
        mutation_count: usize,
        invalidation: InvalidationSet,
        comparison: TraceComparisonV1,
    ) -> Result<Self, HarnessError> {
        Ok(Self {
            sequence,
            transaction,
            operations,
            before_generation,
            after_generation,
            outcome,
            mutation_count: u32::try_from(mutation_count).map_err(|_| arithmetic_error())?,
            invalidation,
            comparison,
        })
    }

    /// Returns the dense zero-based event sequence.
    #[must_use]
    pub const fn sequence(&self) -> u32 {
        self.sequence
    }

    /// Returns the artifact-local transaction identifier.
    #[must_use]
    pub const fn transaction(&self) -> TransactionIdV1 {
        self.transaction
    }

    /// Returns operation identifiers in transaction order.
    #[must_use]
    pub fn operations(&self) -> &[OperationIdV1] {
        &self.operations
    }

    /// Returns the logical generation before the candidate attempt.
    #[must_use]
    pub const fn before_generation(&self) -> u64 {
        self.before_generation
    }

    /// Returns the logical generation after the candidate attempt.
    #[must_use]
    pub const fn after_generation(&self) -> u64 {
        self.after_generation
    }

    /// Returns the closed candidate outcome.
    #[must_use]
    pub const fn outcome(&self) -> TraceOutcomeV1 {
        self.outcome
    }

    /// Returns the observed mutation-record count.
    #[must_use]
    pub const fn mutation_count(&self) -> u32 {
        self.mutation_count
    }

    /// Returns the deterministic invalidation union.
    #[must_use]
    pub const fn invalidation(&self) -> InvalidationSet {
        self.invalidation
    }

    /// Returns the oracle comparison result.
    #[must_use]
    pub const fn comparison(&self) -> TraceComparisonV1 {
        self.comparison
    }
}

/// Bounded logical trace for one successfully replayed generated case.
#[derive(Clone, Eq, PartialEq)]
pub struct LogicalTraceV1 {
    case: GeneratedCaseV1,
    report: ReplayReportV1,
    events: Vec<TraceEventV1>,
    canonical_bytes: Vec<u8>,
}

impl LogicalTraceV1 {
    pub(crate) fn build(
        case: GeneratedCaseV1,
        report: ReplayReportV1,
        events: Vec<TraceEventV1>,
        max_bytes: usize,
    ) -> Result<Self, HarnessError> {
        let canonical_bytes = encode_events(&events, max_bytes.min(TRANSIENT_TRACE_BYTES_V1))?;
        Ok(Self {
            case,
            report,
            events,
            canonical_bytes,
        })
    }

    /// Returns the exact generated case replayed by this trace.
    #[must_use]
    pub const fn case(&self) -> &GeneratedCaseV1 {
        &self.case
    }

    /// Returns the successful replay summary.
    #[must_use]
    pub const fn report(&self) -> ReplayReportV1 {
        self.report
    }

    /// Returns logical events in dense sequence order.
    #[must_use]
    pub fn events(&self) -> &[TraceEventV1] {
        &self.events
    }

    /// Returns canonical event records with exactly one final LF.
    #[must_use]
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.canonical_bytes
    }
}

impl fmt::Debug for LogicalTraceV1 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LogicalTraceV1")
            .field("fixture_revision", &self.case.fixture_revision())
            .field("event_count", &self.events.len())
            .field("canonical_byte_count", &self.canonical_bytes.len())
            .finish()
    }
}

fn encode_events(events: &[TraceEventV1], max_bytes: usize) -> Result<Vec<u8>, HarnessError> {
    let mut bytes = Vec::new();
    for event in events {
        let line = encode_event(event)?;
        let next = bytes
            .len()
            .checked_add(line.len())
            .ok_or_else(arithmetic_error)?;
        if next > max_bytes {
            return Err(HarnessError::limit(HarnessLimitKind::TraceBytes));
        }
        bytes.extend_from_slice(line.as_bytes());
    }
    Ok(bytes)
}

fn encode_event(event: &TraceEventV1) -> Result<String, HarnessError> {
    let mut line = String::new();
    write!(
        line,
        "event|{}|{}|",
        event.sequence,
        event.transaction.get()
    )
    .map_err(|_| arithmetic_error())?;
    for (index, operation) in event.operations.iter().enumerate() {
        if index != 0 {
            line.push(',');
        }
        write!(line, "{}", operation.get()).map_err(|_| arithmetic_error())?;
    }
    write!(
        line,
        "|{}|{}|{}|{}|",
        event.before_generation,
        event.after_generation,
        outcome_word(event.outcome),
        event.mutation_count
    )
    .map_err(|_| arithmetic_error())?;
    write_invalidation(&mut line, event.invalidation)?;
    writeln!(line, "|{}", comparison_word(event.comparison)).map_err(|_| arithmetic_error())?;
    Ok(line)
}

fn outcome_word(outcome: TraceOutcomeV1) -> String {
    match outcome {
        TraceOutcomeV1::Commit => "commit".to_owned(),
        TraceOutcomeV1::Noop => "noop".to_owned(),
        TraceOutcomeV1::Reject(rejection) => format!("reject:{}", rejection.code()),
    }
}

fn write_invalidation(
    output: &mut String,
    invalidation: InvalidationSet,
) -> Result<(), HarnessError> {
    if invalidation.is_empty() {
        output.push('-');
        return Ok(());
    }
    for (index, class) in invalidation.iter().enumerate() {
        if index != 0 {
            output.push(',');
        }
        output.push_str(invalidation_word(class));
    }
    Ok(())
}

const fn invalidation_word(class: InvalidationClass) -> &'static str {
    match class {
        InvalidationClass::Structure => "structure",
        InvalidationClass::StyleMatch => "style-match",
        InvalidationClass::Intrinsic => "intrinsic",
        InvalidationClass::Layout => "layout",
        InvalidationClass::Semantics => "semantics",
        InvalidationClass::HitTest => "hit-test",
        InvalidationClass::Paint => "paint",
        InvalidationClass::Composition => "composition",
        InvalidationClass::Surface => "surface",
    }
}

const fn comparison_word(comparison: TraceComparisonV1) -> &'static str {
    match comparison {
        TraceComparisonV1::Match => "match",
        TraceComparisonV1::Mismatch => "mismatch",
    }
}

fn arithmetic_error() -> HarnessError {
    HarnessError::new(crate::error::HarnessErrorKind::ArithmeticExhausted)
}
