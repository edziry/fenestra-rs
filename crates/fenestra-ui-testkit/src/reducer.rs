/// Completion status produced by the deterministic V1 reducer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReductionCompletionV1 {
    /// No remaining V1 transform preserved the target failure.
    FixedPoint,
    /// The configured evaluation budget was consumed first.
    BudgetExhausted,
}

impl ReductionCompletionV1 {
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::FixedPoint => "fixed-point",
            Self::BudgetExhausted => "budget-exhausted",
        }
    }
}
