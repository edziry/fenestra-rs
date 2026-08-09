mod limits;
mod partial;
mod view;

#[cfg(test)]
mod tests;

use fenestra_ui_ir::prototype::ValidatedConstruction;
use fenestra_ui_runtime::prototype::CommittedRuntimeSnapshot;

use crate::error::HarnessError;
use crate::fixture::HarnessLimitsV1;
use crate::identity::IdentityIndexV1;
use crate::semantic::NormalizedStateV1;

pub(crate) struct ObservedSnapshotV1 {
    normalized: NormalizedStateV1,
    identities: IdentityIndexV1,
}

impl ObservedSnapshotV1 {
    pub(super) fn new(normalized: NormalizedStateV1, identities: IdentityIndexV1) -> Self {
        Self {
            normalized,
            identities,
        }
    }

    pub(crate) fn normalized(&self) -> &NormalizedStateV1 {
        &self.normalized
    }

    pub(crate) fn identities(&self) -> &IdentityIndexV1 {
        &self.identities
    }

    fn into_normalized(self) -> NormalizedStateV1 {
        self.normalized
    }
}

/// Observes a committed runtime state through public queries only.
pub fn observe_snapshot_v1(
    construction: &ValidatedConstruction,
    snapshot: &CommittedRuntimeSnapshot,
    limits: HarnessLimitsV1,
) -> Result<NormalizedStateV1, HarnessError> {
    observe_snapshot_indexed_v1(construction, snapshot, limits)
        .map(ObservedSnapshotV1::into_normalized)
}

pub(crate) fn observe_snapshot_indexed_v1(
    construction: &ValidatedConstruction,
    snapshot: &CommittedRuntimeSnapshot,
    limits: HarnessLimitsV1,
) -> Result<ObservedSnapshotV1, HarnessError> {
    partial::observe_snapshot_indexed_v1(construction, snapshot, limits)
}
