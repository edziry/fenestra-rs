use crate::error::{HarnessError, HarnessErrorKind, HarnessLimitKind};
use crate::fixture::HarnessLimitsV1;
use crate::semantic::NodePathV1;

#[cfg(test)]
mod tests;

pub(super) fn ensure_path_depth(
    path: &NodePathV1,
    limits: HarnessLimitsV1,
) -> Result<(), HarnessError> {
    if path.depth() > limits.path_depth() {
        Err(HarnessError::limit(HarnessLimitKind::PathDepth))
    } else {
        Ok(())
    }
}

pub(super) fn ensure_next_count(
    current: usize,
    limit: usize,
    kind: HarnessLimitKind,
) -> Result<(), HarnessError> {
    checked_increment(current, limit, kind).map(|_| ())
}

pub(super) fn checked_increment(
    current: usize,
    limit: usize,
    kind: HarnessLimitKind,
) -> Result<usize, HarnessError> {
    let next = current.checked_add(1).ok_or_else(arithmetic_error)?;
    if next > limit {
        Err(HarnessError::limit(kind))
    } else {
        Ok(next)
    }
}

pub(super) fn arithmetic_error() -> HarnessError {
    HarnessError::new(HarnessErrorKind::ArithmeticExhausted)
}

pub(super) fn state_mismatch() -> HarnessError {
    HarnessError::new(HarnessErrorKind::StateMismatch)
}
