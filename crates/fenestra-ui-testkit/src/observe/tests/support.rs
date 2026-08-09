use fenestra_ui_ir::prototype::{ComponentTypeId, PropertyId, PropertyValue, TemplateNodeId};
use fenestra_ui_runtime::prototype::{CommittedRuntimeSnapshot, FragmentId, NodeId, UiRuntime};

use super::super::view::SnapshotViewV1;
use super::super::{
    ObservationOutcomeV1, ObservedSnapshotV1, observe_snapshot_against_view_v1,
    observe_snapshot_indexed_v1,
};
use crate::error::HarnessError;
use crate::fingerprint::{
    FailureFingerprintKindV1, FingerprintFieldV1, FingerprintLocationV1, FingerprintSummaryV1,
};
use crate::fixture::RuntimeOracleFixtureV1;
use crate::model::clean_rebuild_v1;
use crate::semantic::{NodePathV1, NormalizedStateV1};

pub(super) enum NodeViewDefectV1 {
    Template {
        node: NodePathV1,
        observed: Option<TemplateNodeId>,
    },
    Component {
        node: NodePathV1,
        observed: Option<ComponentTypeId>,
    },
    Property {
        node: NodePathV1,
        property: PropertyId,
        observed: Option<PropertyValue>,
    },
    Parent {
        node: NodePathV1,
        observed: Option<NodePathV1>,
    },
}

enum ResolvedNodeViewDefectV1 {
    Template {
        node: NodeId,
        observed: Option<TemplateNodeId>,
    },
    Component {
        node: NodeId,
        observed: Option<ComponentTypeId>,
    },
    Property {
        node: NodeId,
        property: PropertyId,
        observed: Option<PropertyValue>,
    },
    Parent {
        node: NodeId,
        observed: Option<NodeId>,
    },
}

pub(super) struct ObservationCaseV1 {
    fixture: RuntimeOracleFixtureV1,
    snapshot: CommittedRuntimeSnapshot,
    expected: NormalizedStateV1,
    identities: crate::identity::IdentityIndexV1,
}

impl ObservationCaseV1 {
    pub(super) fn initial() -> Self {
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

    pub(super) fn expected(&self) -> &NormalizedStateV1 {
        &self.expected
    }

    pub(super) fn observe(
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

struct DefectViewV1<'a> {
    snapshot: &'a CommittedRuntimeSnapshot,
    defect: Option<ResolvedNodeViewDefectV1>,
}

impl<'a> DefectViewV1<'a> {
    fn new(
        snapshot: &'a CommittedRuntimeSnapshot,
        identities: &crate::identity::IdentityIndexV1,
        defect: Option<NodeViewDefectV1>,
    ) -> Self {
        let defect = defect.map(|defect| match defect {
            NodeViewDefectV1::Template { node, observed } => ResolvedNodeViewDefectV1::Template {
                node: resolve_node(identities, &node),
                observed,
            },
            NodeViewDefectV1::Component { node, observed } => ResolvedNodeViewDefectV1::Component {
                node: resolve_node(identities, &node),
                observed,
            },
            NodeViewDefectV1::Property {
                node,
                property,
                observed,
            } => ResolvedNodeViewDefectV1::Property {
                node: resolve_node(identities, &node),
                property,
                observed,
            },
            NodeViewDefectV1::Parent { node, observed } => ResolvedNodeViewDefectV1::Parent {
                node: resolve_node(identities, &node),
                observed: observed.map(|path| resolve_node(identities, &path)),
            },
        });
        Self { snapshot, defect }
    }
}

impl SnapshotViewV1 for DefectViewV1<'_> {
    fn root(&self) -> NodeId {
        self.snapshot.root()
    }

    fn node_count(&self) -> usize {
        self.snapshot.node_count()
    }

    fn fragment_count(&self) -> usize {
        self.snapshot.fragment_count()
    }

    fn property_slot_count(&self) -> usize {
        self.snapshot.property_slot_count()
    }

    fn template(&self, node: NodeId) -> Option<TemplateNodeId> {
        match &self.defect {
            Some(ResolvedNodeViewDefectV1::Template {
                node: target,
                observed,
            }) if node == *target => *observed,
            _ => self.snapshot.template(node),
        }
    }

    fn component(&self, node: NodeId) -> Option<ComponentTypeId> {
        match &self.defect {
            Some(ResolvedNodeViewDefectV1::Component {
                node: target,
                observed,
            }) if node == *target => *observed,
            _ => self.snapshot.component(node),
        }
    }

    fn property(&self, node: NodeId, property: PropertyId) -> Option<PropertyValue> {
        match &self.defect {
            Some(ResolvedNodeViewDefectV1::Property {
                node: target,
                property: target_property,
                observed,
            }) if node == *target && property == *target_property => observed.clone(),
            _ => self.snapshot.property(node, property).cloned(),
        }
    }

    fn parent(&self, node: NodeId) -> Option<NodeId> {
        match &self.defect {
            Some(ResolvedNodeViewDefectV1::Parent {
                node: target,
                observed,
            }) if node == *target => *observed,
            _ => self.snapshot.parent(node),
        }
    }

    fn child_count(&self, node: NodeId) -> Option<usize> {
        self.snapshot.children(node).map(<[NodeId]>::len)
    }

    fn child_at(&self, node: NodeId, index: usize) -> Option<NodeId> {
        self.snapshot.children(node)?.get(index).copied()
    }

    fn fragment(
        &self,
        owner: NodeId,
        descriptor: fenestra_ui_ir::prototype::StructuralRegionId,
    ) -> Option<FragmentId> {
        self.snapshot.fragment(owner, descriptor)
    }

    fn keyed_count(&self, fragment: FragmentId) -> Option<usize> {
        self.snapshot
            .keyed_members(fragment)
            .map(|members| members.len())
    }

    fn keyed_at(&self, fragment: FragmentId, index: usize) -> Option<(u64, NodeId)> {
        self.snapshot.keyed_members(fragment)?.nth(index)
    }
}

fn resolve_node(identities: &crate::identity::IdentityIndexV1, path: &NodePathV1) -> NodeId {
    identities.node(path).expect("semantic node should resolve")
}

pub(super) fn assert_state_mismatch(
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
