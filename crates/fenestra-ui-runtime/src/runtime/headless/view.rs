use std::fmt;

use fenestra_ui_ir::prototype::{PropertyId, PropertyValue};

use crate::logical_tree::NodeId;

use super::HeadlessSurface;
use super::types::{ComputedStyleRecord, HeadlessProjectionState};
use crate::runtime::state::RuntimeGeneration;

/// Immutable view of one node's materialized property values.
#[derive(Clone, Copy)]
pub struct ComputedStyleView<'a> {
    record: &'a ComputedStyleRecord,
}

impl<'a> ComputedStyleView<'a> {
    /// Returns one materialized property value.
    #[must_use]
    pub fn property(self, property: PropertyId) -> Option<&'a PropertyValue> {
        self.record
            .properties
            .iter()
            .find(|candidate| candidate.id == property)
            .map(|candidate| &candidate.value)
    }
}

impl fmt::Debug for ComputedStyleView<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ComputedStyleView")
            .field("property_count", &self.record.properties.len())
            .finish()
    }
}

/// Immutable view of the headless projection in one committed generation.
#[derive(Clone, Copy)]
pub struct HeadlessProjectionView<'a> {
    state: &'a HeadlessProjectionState,
    generation: RuntimeGeneration,
}

impl<'a> HeadlessProjectionView<'a> {
    pub(crate) const fn new(
        state: &'a HeadlessProjectionState,
        generation: RuntimeGeneration,
    ) -> Self {
        Self { state, generation }
    }

    /// Returns the committed generation shared with the logical snapshot.
    #[must_use]
    pub const fn generation(self) -> RuntimeGeneration {
        self.generation
    }

    /// Returns the logical surface retained by this generation.
    #[must_use]
    pub const fn surface(self) -> HeadlessSurface {
        self.state.surface
    }

    /// Resolves one live node's computed-style record.
    #[must_use]
    pub fn computed_style(self, node: NodeId) -> Option<ComputedStyleView<'a>> {
        self.state
            .computed_styles
            .iter()
            .find(|candidate| candidate.node == node)
            .map(|record| ComputedStyleView { record })
    }

    /// Returns the number of computed-style records.
    #[must_use]
    pub fn computed_style_count(self) -> usize {
        self.state.computed_styles.len()
    }
}

impl fmt::Debug for HeadlessProjectionView<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HeadlessProjectionView")
            .field("generation", &self.generation)
            .field("computed_style_count", &self.state.computed_styles.len())
            .finish_non_exhaustive()
    }
}
