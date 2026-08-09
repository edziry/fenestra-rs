use fenestra_ui_runtime::prototype::RuntimeCapacity;

use crate::case::{GeneratedCaseV1, GeneratorConfigV1, SeedV1};
use crate::failure::ReplayFailureV1;
use crate::fixture::ReplayConfigV1;
use crate::trace::{TraceEventV1, TraceFaultV1};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ArtifactFixtureMetadataV1 {
    fixture_revision: u32,
    schema_format: u32,
    schema_namespace: u64,
    schema_revision: u32,
    construction_format: u32,
}

impl ArtifactFixtureMetadataV1 {
    pub(super) const fn new(
        fixture_revision: u32,
        schema_format: u32,
        schema_namespace: u64,
        schema_revision: u32,
        construction_format: u32,
    ) -> Self {
        Self {
            fixture_revision,
            schema_format,
            schema_namespace,
            schema_revision,
            construction_format,
        }
    }

    pub(super) const fn fixture_revision(self) -> u32 {
        self.fixture_revision
    }

    pub(super) const fn schema_format(self) -> u32 {
        self.schema_format
    }

    pub(super) const fn schema_namespace(self) -> u64 {
        self.schema_namespace
    }

    pub(super) const fn schema_revision(self) -> u32 {
        self.schema_revision
    }

    pub(super) const fn construction_format(self) -> u32 {
        self.construction_format
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ArtifactReplayConfigV1 {
    fields: [usize; 6],
}

impl ArtifactReplayConfigV1 {
    pub(super) const fn new(fields: [usize; 6]) -> Self {
        Self { fields }
    }

    pub(super) const fn fields(self) -> [usize; 6] {
        self.fields
    }

    const fn runtime_capacity(self) -> RuntimeCapacity {
        let [
            operations,
            structural,
            nodes,
            fragments,
            properties,
            retained,
        ] = self.fields;
        RuntimeCapacity::new(
            operations, structural, nodes, fragments, properties, retained,
        )
    }
}

impl PartialEq<ReplayConfigV1> for ArtifactReplayConfigV1 {
    fn eq(&self, other: &ReplayConfigV1) -> bool {
        self.runtime_capacity() == other.runtime_capacity()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ReductionCompletionV1 {
    FixedPoint,
    BudgetExhausted,
}

impl ReductionCompletionV1 {
    pub(super) const fn word(self) -> &'static str {
        match self {
            Self::FixedPoint => "fixed-point",
            Self::BudgetExhausted => "budget-exhausted",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ArtifactReductionV1 {
    max_evaluations: u32,
    used_evaluations: u32,
    completion: ReductionCompletionV1,
}

impl ArtifactReductionV1 {
    pub(super) const fn new(
        max_evaluations: u32,
        used_evaluations: u32,
        completion: ReductionCompletionV1,
    ) -> Self {
        Self {
            max_evaluations,
            used_evaluations,
            completion,
        }
    }

    pub(super) const fn max_evaluations(self) -> u32 {
        self.max_evaluations
    }

    pub(super) const fn used_evaluations(self) -> u32 {
        self.used_evaluations
    }

    pub(super) const fn completion(self) -> ReductionCompletionV1 {
        self.completion
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct FailureArtifactV1 {
    fixture: ArtifactFixtureMetadataV1,
    replay_config: ArtifactReplayConfigV1,
    generator_config: GeneratorConfigV1,
    seed: SeedV1,
    original_case: GeneratedCaseV1,
    fault: TraceFaultV1,
    original_failure: ReplayFailureV1,
    reduction: ArtifactReductionV1,
    minimized_case: GeneratedCaseV1,
    minimized_failure: ReplayFailureV1,
    events: Vec<TraceEventV1>,
}

impl FailureArtifactV1 {
    #[allow(clippy::too_many_arguments)]
    pub(super) const fn new(
        fixture: ArtifactFixtureMetadataV1,
        replay_config: ArtifactReplayConfigV1,
        generator_config: GeneratorConfigV1,
        seed: SeedV1,
        original_case: GeneratedCaseV1,
        fault: TraceFaultV1,
        original_failure: ReplayFailureV1,
        reduction: ArtifactReductionV1,
        minimized_case: GeneratedCaseV1,
        minimized_failure: ReplayFailureV1,
        events: Vec<TraceEventV1>,
    ) -> Self {
        Self {
            fixture,
            replay_config,
            generator_config,
            seed,
            original_case,
            fault,
            original_failure,
            reduction,
            minimized_case,
            minimized_failure,
            events,
        }
    }

    pub(super) const fn fixture(&self) -> ArtifactFixtureMetadataV1 {
        self.fixture
    }

    pub(super) const fn replay_config(&self) -> ArtifactReplayConfigV1 {
        self.replay_config
    }

    pub(super) const fn generator_config(&self) -> GeneratorConfigV1 {
        self.generator_config
    }

    pub(super) const fn seed(&self) -> SeedV1 {
        self.seed
    }

    pub(super) const fn original_case(&self) -> &GeneratedCaseV1 {
        &self.original_case
    }

    pub(super) const fn fault(&self) -> TraceFaultV1 {
        self.fault
    }

    pub(super) const fn original_failure(&self) -> &ReplayFailureV1 {
        &self.original_failure
    }

    pub(super) const fn reduction(&self) -> ArtifactReductionV1 {
        self.reduction
    }

    pub(super) const fn minimized_case(&self) -> &GeneratedCaseV1 {
        &self.minimized_case
    }

    pub(super) const fn minimized_failure(&self) -> &ReplayFailureV1 {
        &self.minimized_failure
    }

    pub(super) fn events(&self) -> &[TraceEventV1] {
        &self.events
    }
}
