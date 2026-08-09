use fenestra_ui_ir::prototype::{
    ComponentTypeId, PropertyId, PropertyValue, StructuralRegionId, TemplateNodeId,
};
use fenestra_ui_runtime::prototype::{CommittedRuntimeSnapshot, FragmentId, NodeId};

use super::super::super::view::SnapshotViewV1;
use crate::identity::IdentityIndexV1;
use crate::semantic::{FragmentPathV1, NodePathV1, NormalizedStateV1};

pub(in crate::observe::tests) enum NodeViewDefectV1 {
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

pub(in crate::observe::tests) enum ViewDefectV1 {
    Node(NodeViewDefectV1),
    HiddenFragmentBinding {
        fragment: FragmentPathV1,
    },
    SwappedKeyedMembers {
        fragment: FragmentPathV1,
        left: usize,
        right: usize,
    },
    SwappedChildren {
        node: NodePathV1,
        left: usize,
        right: usize,
    },
}

impl From<NodeViewDefectV1> for ViewDefectV1 {
    fn from(defect: NodeViewDefectV1) -> Self {
        Self::Node(defect)
    }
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

enum ResolvedViewDefectV1 {
    Node(ResolvedNodeViewDefectV1),
    HiddenFragmentBinding {
        owner: NodeId,
        descriptor: StructuralRegionId,
    },
    SwappedKeyedMembers {
        fragment: FragmentId,
        left: usize,
        right: usize,
    },
    SwappedChildren {
        node: NodeId,
        left: usize,
        right: usize,
    },
}

pub(super) struct DefectViewV1<'a> {
    snapshot: &'a CommittedRuntimeSnapshot,
    defects: Vec<ResolvedViewDefectV1>,
}

impl<'a> DefectViewV1<'a> {
    pub(super) fn new(
        snapshot: &'a CommittedRuntimeSnapshot,
        identities: &IdentityIndexV1,
        expected: &NormalizedStateV1,
        defects: Vec<ViewDefectV1>,
    ) -> Self {
        let defects = defects
            .into_iter()
            .map(|defect| resolve_defect(defect, identities, expected))
            .collect();
        Self { snapshot, defects }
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
        for defect in &self.defects {
            if let ResolvedViewDefectV1::Node(ResolvedNodeViewDefectV1::Template {
                node: target,
                observed,
            }) = defect
                && node == *target
            {
                return *observed;
            }
        }
        self.snapshot.template(node)
    }

    fn component(&self, node: NodeId) -> Option<ComponentTypeId> {
        for defect in &self.defects {
            if let ResolvedViewDefectV1::Node(ResolvedNodeViewDefectV1::Component {
                node: target,
                observed,
            }) = defect
                && node == *target
            {
                return *observed;
            }
        }
        self.snapshot.component(node)
    }

    fn property(&self, node: NodeId, property: PropertyId) -> Option<PropertyValue> {
        for defect in &self.defects {
            if let ResolvedViewDefectV1::Node(ResolvedNodeViewDefectV1::Property {
                node: target,
                property: target_property,
                observed,
            }) = defect
                && node == *target
                && property == *target_property
            {
                return observed.clone();
            }
        }
        self.snapshot.property(node, property).cloned()
    }

    fn parent(&self, node: NodeId) -> Option<NodeId> {
        for defect in &self.defects {
            if let ResolvedViewDefectV1::Node(ResolvedNodeViewDefectV1::Parent {
                node: target,
                observed,
            }) = defect
                && node == *target
            {
                return *observed;
            }
        }
        self.snapshot.parent(node)
    }

    fn child_count(&self, node: NodeId) -> Option<usize> {
        self.snapshot.children(node).map(<[NodeId]>::len)
    }

    fn child_at(&self, node: NodeId, index: usize) -> Option<NodeId> {
        let index = self
            .defects
            .iter()
            .fold(index, |index, defect| match defect {
                ResolvedViewDefectV1::SwappedChildren {
                    node: target,
                    left,
                    right,
                } if node == *target => swapped_index(index, *left, *right),
                _ => index,
            });
        self.snapshot.children(node)?.get(index).copied()
    }

    fn fragment(
        &self,
        owner: NodeId,
        descriptor: fenestra_ui_ir::prototype::StructuralRegionId,
    ) -> Option<FragmentId> {
        if self.defects.iter().any(|defect| {
            matches!(
                defect,
                ResolvedViewDefectV1::HiddenFragmentBinding {
                    owner: target_owner,
                    descriptor: target_descriptor,
                } if owner == *target_owner && descriptor == *target_descriptor
            )
        }) {
            return None;
        }
        self.snapshot.fragment(owner, descriptor)
    }

    fn keyed_count(&self, fragment: FragmentId) -> Option<usize> {
        self.snapshot
            .keyed_members(fragment)
            .map(|members| members.len())
    }

    fn keyed_at(&self, fragment: FragmentId, index: usize) -> Option<(u64, NodeId)> {
        let index = self
            .defects
            .iter()
            .fold(index, |index, defect| match defect {
                ResolvedViewDefectV1::SwappedKeyedMembers {
                    fragment: target,
                    left,
                    right,
                } if fragment == *target => swapped_index(index, *left, *right),
                _ => index,
            });
        self.snapshot.keyed_members(fragment)?.nth(index)
    }
}

fn resolve_defect(
    defect: ViewDefectV1,
    identities: &IdentityIndexV1,
    expected: &NormalizedStateV1,
) -> ResolvedViewDefectV1 {
    match defect {
        ViewDefectV1::Node(defect) => {
            ResolvedViewDefectV1::Node(resolve_node_defect(defect, identities))
        }
        ViewDefectV1::HiddenFragmentBinding { fragment } => {
            let descriptor = expected
                .fragment(&fragment)
                .expect("semantic fragment should exist")
                .descriptor();
            ResolvedViewDefectV1::HiddenFragmentBinding {
                owner: resolve_node(identities, fragment.owner()),
                descriptor,
            }
        }
        ViewDefectV1::SwappedKeyedMembers {
            fragment,
            left,
            right,
        } => ResolvedViewDefectV1::SwappedKeyedMembers {
            fragment: identities
                .fragment(&fragment)
                .expect("semantic fragment should resolve"),
            left,
            right,
        },
        ViewDefectV1::SwappedChildren { node, left, right } => {
            ResolvedViewDefectV1::SwappedChildren {
                node: resolve_node(identities, &node),
                left,
                right,
            }
        }
    }
}

fn resolve_node_defect(
    defect: NodeViewDefectV1,
    identities: &IdentityIndexV1,
) -> ResolvedNodeViewDefectV1 {
    match defect {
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
    }
}

fn swapped_index(index: usize, left: usize, right: usize) -> usize {
    if index == left {
        right
    } else if index == right {
        left
    } else {
        index
    }
}

fn resolve_node(identities: &IdentityIndexV1, path: &NodePathV1) -> NodeId {
    identities.node(path).expect("semantic node should resolve")
}
