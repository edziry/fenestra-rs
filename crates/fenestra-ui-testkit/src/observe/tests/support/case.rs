use fenestra_ui_runtime::prototype::{CommittedRuntimeSnapshot, UiRuntime};

use super::super::super::{
    ObservationOutcomeV1, ObservedSnapshotV1, observe_snapshot_against_view_v1,
    observe_snapshot_indexed_v1,
};
use super::view::{DefectViewV1, NodeViewDefectV1};
use crate::error::HarnessError;
use crate::fingerprint::{
    FailureFingerprintKindV1, FingerprintFieldV1, FingerprintLocationV1, FingerprintSummaryV1,
};
use crate::fixture::RuntimeOracleFixtureV1;
use crate::identity::IdentityIndexV1;
use crate::model::clean_rebuild_v1;
use crate::semantic::NormalizedStateV1;

pub(in crate::observe::tests) struct ObservationCaseV1 {
    fixture: RuntimeOracleFixtureV1,
    snapshot: CommittedRuntimeSnapshot,
    expected: NormalizedStateV1,
    identities: IdentityIndexV1,
}

impl ObservationCaseV1 {
    pub(in crate::observe::tests) fn initial() -> Self {
        let fixture = RuntimeOracleFixtureV1::build().expect("fixture should validate");
        let desired = crate::desired::DesiredStateV1::from_construction(
            fixture.construction(),
            fixture.harness_limits(),
        )
        .expect("desired state should initialize");
        let runtime = UiRuntime::new(
            fixture.construction().clone(),
            fixture.replay_config().runtime_capacity(),
        )
        .expect("runtime should initialize");
        let snapshot = runtime.committed();
        let expected = clean_rebuild_v1(fixture.construction(), &desired, fixture.harness_limits())
            .expect("clean state should rebuild");
        let ObservedSnapshotV1 { identities, .. } = observe_snapshot_indexed_v1(
            fixture.construction(),
            &snapshot,
            fixture.harness_limits(),
        )
        .expect("clean snapshot should observe");
        Self {
            fixture,
            snapshot,
            expected,
            identities,
        }
    }

    pub(in crate::observe::tests) fn expected(&self) -> &NormalizedStateV1 {
        &self.expected
    }

    pub(in crate::observe::tests) fn observe(
        &self,
        defect: Option<NodeViewDefectV1>,
    ) -> Result<ObservationOutcomeV1, HarnessError> {
        let view = DefectViewV1::new(&self.snapshot, &self.identities, defect);
        observe_snapshot_against_view_v1(
            self.fixture.construction(),
            &self.expected,
            &view,
            self.fixture.harness_limits(),
        )
    }
}

pub(in crate::observe::tests) fn assert_state_mismatch(
    result: Result<ObservationOutcomeV1, HarnessError>,
    location: FingerprintLocationV1,
    field: FingerprintFieldV1,
    expected: FingerprintSummaryV1,
    observed: FingerprintSummaryV1,
) {
    let outcome = result.expect("diagnostic observation should remain operational");
    let ObservationOutcomeV1::Mismatch(fingerprint) = outcome else {
        panic!("observation should report a mismatch");
    };
    assert_eq!(fingerprint.kind(), FailureFingerprintKindV1::StateMismatch);
    assert_eq!(fingerprint.location(), &location);
    assert_eq!(fingerprint.field(), field);
    assert_eq!(fingerprint.expected(), &expected);
    assert_eq!(fingerprint.observed(), &observed);
}
