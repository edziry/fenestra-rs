//! Structured semantic failure identities for deterministic oracle replay.

mod compare;
mod types;

#[cfg(test)]
mod tests;

pub(crate) use compare::compare_normalized_state_v1;
pub use types::{
    FailureFingerprintKindV1, FailureFingerprintV1, FingerprintFieldV1, FingerprintLocationV1,
    FingerprintSummaryV1,
};
