use fenestra_ui_ir::prototype::{ChildFactory, TemplateFactory};

use crate::logical_tree::NodeId;

use super::capacity::RuntimeCapacity;
use super::change::{StateEditError, StructuralTracker};
use super::error::CapacityKind;
use super::fragment::{Fragment, FragmentId, KeyedMember};
use super::mutation::ManifestItem;
use super::state::{ChildGroup, PropertySlot, RuntimeNode, RuntimeState};

#[derive(Clone, Copy)]
pub(crate) struct FactoryFootprint {
    nodes: usize,
    fragments: usize,
    property_slots: usize,
}

impl FactoryFootprint {
    pub(crate) fn structural(self) -> Result<usize, StateEditError> {
        self.nodes
            .checked_add(self.fragments)
            .ok_or(StateEditError::Capacity(CapacityKind::StructuralChanges))
    }
}

enum PopulateTask<'a> {
    Node {
        node: NodeId,
        children: Vec<ChildFactory<'a>>,
        next: usize,
    },
    Region {
        fragment: FragmentId,
        repeat_body: TemplateFactory<'a>,
        keys: Vec<u64>,
        next: usize,
    },
}

impl RuntimeState {
    pub(crate) fn factory_footprint(
        root: TemplateFactory<'_>,
    ) -> Result<FactoryFootprint, StateEditError> {
        let mut footprint = FactoryFootprint {
            nodes: 0,
            fragments: 0,
            property_slots: 0,
        };
        let mut pending = vec![(root, 1usize)];
        while let Some((template, multiplicity)) = pending.pop() {
            footprint.nodes = footprint
                .nodes
                .checked_add(multiplicity)
                .ok_or(StateEditError::Capacity(CapacityKind::LiveNodes))?;
            let property_slots = template
                .component()
                .properties()
                .count()
                .checked_mul(multiplicity)
                .ok_or(StateEditError::Capacity(CapacityKind::LivePropertySlots))?;
            footprint.property_slots = footprint
                .property_slots
                .checked_add(property_slots)
                .ok_or(StateEditError::Capacity(CapacityKind::LivePropertySlots))?;
            let children = template.children().collect::<Vec<_>>();
            for child in children.into_iter().rev() {
                match child {
                    ChildFactory::Static { template, .. } => {
                        pending.push((template, multiplicity));
                    }
                    ChildFactory::Region { region, .. } => {
                        footprint.fragments = footprint
                            .fragments
                            .checked_add(multiplicity)
                            .ok_or(StateEditError::Capacity(CapacityKind::LiveFragments))?;
                        let key_count = region.initial_keys().count();
                        if key_count != 0 {
                            let repeated = multiplicity
                                .checked_mul(key_count)
                                .ok_or(StateEditError::Capacity(CapacityKind::LiveNodes))?;
                            pending.push((region.repeat_body(), repeated));
                        }
                    }
                }
            }
        }
        Ok(footprint)
    }

    pub(crate) fn preflight_initial(
        &self,
        footprint: FactoryFootprint,
        capacity: RuntimeCapacity,
    ) -> Result<(), StateEditError> {
        self.check_live_footprint(footprint, capacity)
    }

    pub(crate) fn preflight_created(
        &self,
        footprint: FactoryFootprint,
        capacity: RuntimeCapacity,
        structural: &mut StructuralTracker,
    ) -> Result<(), StateEditError> {
        structural.reserve(footprint.structural()?)?;
        self.check_live_footprint(footprint, capacity)
    }

    fn check_live_footprint(
        &self,
        footprint: FactoryFootprint,
        capacity: RuntimeCapacity,
    ) -> Result<(), StateEditError> {
        let nodes = self
            .tree
            .len()
            .checked_add(footprint.nodes)
            .ok_or(StateEditError::Capacity(CapacityKind::LiveNodes))?;
        if nodes > capacity.live_nodes() {
            return Err(StateEditError::Capacity(CapacityKind::LiveNodes));
        }
        let fragments = self
            .fragments
            .len()
            .checked_add(footprint.fragments)
            .ok_or(StateEditError::Capacity(CapacityKind::LiveFragments))?;
        if fragments > capacity.live_fragments() {
            return Err(StateEditError::Capacity(CapacityKind::LiveFragments));
        }
        let slots = self
            .property_slot_count
            .checked_add(footprint.property_slots)
            .ok_or(StateEditError::Capacity(CapacityKind::LivePropertySlots))?;
        if slots > capacity.live_property_slots() {
            return Err(StateEditError::Capacity(CapacityKind::LivePropertySlots));
        }
        Ok(())
    }

    pub(crate) fn build_expanded_node(
        &mut self,
        template: TemplateFactory<'_>,
    ) -> Result<RuntimeNode, StateEditError> {
        let component = template.component();
        let properties = component
            .properties()
            .map(|property| {
                Ok(PropertySlot {
                    id: property.id(),
                    value: template
                        .effective_value(property.id())
                        .ok_or(StateEditError::Invariant)?
                        .clone(),
                    invalidation: property.invalidation(),
                })
            })
            .collect::<Result<Vec<_>, StateEditError>>()?;
        self.property_slot_count = self
            .property_slot_count
            .checked_add(properties.len())
            .ok_or(StateEditError::Invariant)?;
        Ok(RuntimeNode {
            template: template.id(),
            component: component.id(),
            properties,
            child_groups: Vec::new(),
        })
    }

    pub(crate) fn populate_expansion<'a>(
        &mut self,
        root: NodeId,
        root_factory: TemplateFactory<'a>,
        manifest: &mut Option<&mut Vec<ManifestItem>>,
    ) -> Result<(), StateEditError> {
        let mut pending = vec![PopulateTask::Node {
            node: root,
            children: root_factory.children().collect(),
            next: 0,
        }];
        while let Some(task) = pending.pop() {
            match task {
                PopulateTask::Node {
                    node,
                    children,
                    next,
                } => {
                    let Some(child) = children.get(next).copied() else {
                        continue;
                    };
                    pending.push(PopulateTask::Node {
                        node,
                        children,
                        next: next + 1,
                    });
                    match child {
                        ChildFactory::Static { template, .. } => {
                            let value = self.build_expanded_node(template)?;
                            let child_node = self
                                .tree
                                .append_child(node, value)
                                .map_err(|_| StateEditError::Invariant)?;
                            Self::record(manifest, ManifestItem::Node(child_node));
                            self.tree
                                .value_mut_for_transaction(node)
                                .ok_or(StateEditError::Invariant)?
                                .child_groups
                                .push(ChildGroup::Static(child_node));
                            pending.push(PopulateTask::Node {
                                node: child_node,
                                children: template.children().collect(),
                                next: 0,
                            });
                        }
                        ChildFactory::Region { region, .. } => {
                            let fragment = self.fragments.insert(Fragment {
                                owner: node,
                                descriptor: region.id(),
                                members: Vec::new(),
                            });
                            Self::record(manifest, ManifestItem::Fragment(fragment));
                            self.tree
                                .value_mut_for_transaction(node)
                                .ok_or(StateEditError::Invariant)?
                                .child_groups
                                .push(ChildGroup::Region(fragment));
                            pending.push(PopulateTask::Region {
                                fragment,
                                repeat_body: region.repeat_body(),
                                keys: region.initial_keys().map(|key| key.value()).collect(),
                                next: 0,
                            });
                        }
                    }
                }
                PopulateTask::Region {
                    fragment,
                    repeat_body,
                    keys,
                    next,
                } => {
                    let Some(key) = keys.get(next).copied() else {
                        continue;
                    };
                    pending.push(PopulateTask::Region {
                        fragment,
                        repeat_body,
                        keys,
                        next: next + 1,
                    });
                    let owner = self
                        .fragments
                        .get(fragment)
                        .map(|stored| stored.owner)
                        .ok_or(StateEditError::Invariant)?;
                    let value = self.build_expanded_node(repeat_body)?;
                    let member = self
                        .tree
                        .append_child(owner, value)
                        .map_err(|_| StateEditError::Invariant)?;
                    Self::record(manifest, ManifestItem::Node(member));
                    self.fragments
                        .get_mut(fragment)
                        .ok_or(StateEditError::Invariant)?
                        .members
                        .push(KeyedMember { key, root: member });
                    pending.push(PopulateTask::Node {
                        node: member,
                        children: repeat_body.children().collect(),
                        next: 0,
                    });
                }
            }
        }
        Ok(())
    }

    fn record(manifest: &mut Option<&mut Vec<ManifestItem>>, item: ManifestItem) {
        if let Some(records) = manifest.as_deref_mut() {
            records.push(item);
        }
    }
}
