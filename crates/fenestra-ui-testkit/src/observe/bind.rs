use std::collections::BTreeMap;

use fenestra_ui_runtime::prototype::{FragmentId, NodeId};

use super::limits::{arithmetic_error, ensure_path_depth, state_mismatch};
use super::view::SnapshotViewV1;
use crate::error::{HarnessError, HarnessLimitKind};
use crate::fixture::HarnessLimitsV1;
use crate::identity::IdentityIndexV1;
use crate::semantic::{FragmentPathV1, NodePathV1, NormalizedStateV1};

pub(super) fn bind_expected_paths_v1<V: SnapshotViewV1 + ?Sized>(
    expected: &NormalizedStateV1,
    view: &V,
    limits: HarnessLimitsV1,
) -> Result<IdentityIndexV1, HarnessError> {
    let root = NodePathV1::root();
    if expected.node(&root).is_none() {
        return Err(state_mismatch());
    }

    let mut nodes = BTreeMap::new();
    let mut fragments = BTreeMap::new();
    nodes.insert(root, view.root());
    let mut observed_memberships = 0_usize;

    for expected_node in expected.nodes() {
        let Some(owner) = nodes.get(expected_node.path()).copied() else {
            continue;
        };
        let mut child_offset = 0_usize;
        for group in expected_node.child_groups() {
            match group {
                crate::semantic::NormalizedChildGroupV1::Static(path) => {
                    ensure_path_depth(path, limits)?;
                    if let Some(child) = view.child_at(owner, child_offset) {
                        insert_node(&mut nodes, path, child)?;
                    }
                    child_offset = checked_add(child_offset, 1)?;
                }
                crate::semantic::NormalizedChildGroupV1::Region(path) => {
                    let expected_fragment = expected.fragment(path).ok_or_else(state_mismatch)?;
                    if let Some(fragment) = view.fragment(owner, expected_fragment.descriptor()) {
                        insert_fragment(&mut fragments, path, fragment)?;
                        if let Some(count) = view.keyed_count(fragment) {
                            observed_memberships = checked_add(observed_memberships, count)?;
                            if observed_memberships > limits.live_memberships() {
                                return Err(HarnessError::limit(HarnessLimitKind::LiveMemberships));
                            }
                            if let Some(members) = read_keyed_members(view, fragment, count) {
                                bind_members(
                                    &mut nodes,
                                    expected_fragment.members(),
                                    &members,
                                    limits,
                                )?;
                            }
                        }
                    }
                    child_offset = checked_add(child_offset, expected_fragment.members().len())?;
                }
            }
        }
    }

    build_identity_index(expected, &nodes, &fragments)
}

fn read_keyed_members<V: SnapshotViewV1 + ?Sized>(
    view: &V,
    fragment: FragmentId,
    count: usize,
) -> Option<Vec<(u64, NodeId)>> {
    (0..count)
        .map(|index| view.keyed_at(fragment, index))
        .collect()
}

fn bind_members(
    nodes: &mut BTreeMap<NodePathV1, NodeId>,
    expected: &[crate::semantic::NormalizedMemberV1],
    observed: &[(u64, NodeId)],
    limits: HarnessLimitsV1,
) -> Result<(), HarnessError> {
    for member in expected {
        ensure_path_depth(member.node(), limits)?;
        let mut matches = observed
            .iter()
            .filter(|(key, _)| *key == member.key())
            .map(|(_, node)| *node);
        let Some(node) = matches.next() else {
            continue;
        };
        if matches.next().is_none() {
            insert_node(nodes, member.node(), node)?;
        }
    }
    Ok(())
}

fn insert_node(
    nodes: &mut BTreeMap<NodePathV1, NodeId>,
    path: &NodePathV1,
    node: NodeId,
) -> Result<(), HarnessError> {
    if nodes.insert(path.clone(), node).is_some() {
        Err(state_mismatch())
    } else {
        Ok(())
    }
}

fn insert_fragment(
    fragments: &mut BTreeMap<FragmentPathV1, FragmentId>,
    path: &FragmentPathV1,
    fragment: FragmentId,
) -> Result<(), HarnessError> {
    if fragments.insert(path.clone(), fragment).is_some() {
        Err(state_mismatch())
    } else {
        Ok(())
    }
}

fn build_identity_index(
    expected: &NormalizedStateV1,
    nodes: &BTreeMap<NodePathV1, NodeId>,
    fragments: &BTreeMap<FragmentPathV1, FragmentId>,
) -> Result<IdentityIndexV1, HarnessError> {
    let mut identities = IdentityIndexV1::default();
    for expected_node in expected.nodes() {
        if let Some(node) = nodes.get(expected_node.path())
            && !identities.record_node(expected_node.path().clone(), *node)
        {
            return Err(state_mismatch());
        }
    }
    for expected_fragment in expected.fragments() {
        if let Some(fragment) = fragments.get(expected_fragment.path())
            && !identities.record_fragment(expected_fragment.path().clone(), *fragment)
        {
            return Err(state_mismatch());
        }
    }
    Ok(identities)
}

fn checked_add(left: usize, right: usize) -> Result<usize, HarnessError> {
    left.checked_add(right).ok_or_else(arithmetic_error)
}
