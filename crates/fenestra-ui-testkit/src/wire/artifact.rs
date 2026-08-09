mod boundary;
mod grammar;
mod state;

#[cfg(test)]
mod tests;

use super::error::{ArtifactDecodeError, ArtifactDecodeErrorKind, ArtifactLimitKind};
use super::scan::{ARTIFACT_BYTES_LIMIT, scan_lines};

pub(super) use boundary::EnvelopeBoundariesV1;

pub(super) fn scan_envelope_v1(
    bytes: &[u8],
) -> Result<EnvelopeBoundariesV1<'_>, ArtifactDecodeError> {
    if bytes.len() > ARTIFACT_BYTES_LIMIT {
        return Err(ArtifactDecodeError::new(
            ArtifactDecodeErrorKind::LimitExceeded(ArtifactLimitKind::ArtifactBytes),
            None,
        ));
    }
    let lines = scan_lines(bytes)?;
    let layout = state::scan_boundaries_v1(&lines)?;
    Ok(EnvelopeBoundariesV1::new(lines, layout))
}
