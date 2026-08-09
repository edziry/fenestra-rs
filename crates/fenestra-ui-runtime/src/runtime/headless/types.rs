use fenestra_ui_ir::prototype::{PropertyId, PropertyValue, ValidatedStyleProgram};

use crate::logical_tree::NodeId;

use super::{HeadlessProjectionSpec, HeadlessSurface};

pub(crate) struct HeadlessRuntimeConfig {
    pub(super) style: ValidatedStyleProgram,
    pub(super) spec: HeadlessProjectionSpec,
}

impl HeadlessRuntimeConfig {
    pub(crate) const fn new(style: ValidatedStyleProgram, spec: HeadlessProjectionSpec) -> Self {
        Self { style, spec }
    }
}

#[derive(Clone)]
pub(crate) struct HeadlessProjectionState {
    pub(super) surface: HeadlessSurface,
    pub(super) computed_styles: Vec<ComputedStyleRecord>,
}

#[derive(Clone)]
pub(super) struct ComputedStyleRecord {
    pub(super) node: NodeId,
    pub(super) properties: Vec<ComputedProperty>,
}

#[derive(Clone)]
pub(super) struct ComputedProperty {
    pub(super) id: PropertyId,
    pub(super) value: PropertyValue,
}
