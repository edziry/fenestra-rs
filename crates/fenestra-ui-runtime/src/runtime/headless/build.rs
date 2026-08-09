use fenestra_ui_ir::prototype::{PropertyId, PropertyValue, TemplateFactory};

use super::HeadlessSurface;
use super::types::{
    ComputedProperty, ComputedStyleRecord, HeadlessProjectionState, HeadlessRuntimeConfig,
};
use crate::runtime::state::RuntimeState;

impl HeadlessRuntimeConfig {
    pub(crate) fn materialized_value(
        &self,
        template: TemplateFactory<'_>,
        property: PropertyId,
    ) -> Option<PropertyValue> {
        self.style
            .assignment(template.id(), property)
            .map(|assignment| assignment.replacement().clone())
            .or_else(|| template.effective_value(property).cloned())
    }
}

impl RuntimeState {
    pub(crate) fn build_headless_projection(
        &self,
        config: &HeadlessRuntimeConfig,
        surface: HeadlessSurface,
    ) -> Result<HeadlessProjectionState, ()> {
        let node_count = self.tree.len();
        if node_count > config.spec.capacity().computed_styles() {
            return Err(());
        }

        let root = self.tree.root().ok_or(())?;
        let mut pending = Vec::with_capacity(node_count);
        pending.push(root);
        let mut computed_styles = Vec::with_capacity(node_count);
        while let Some(node) = pending.pop() {
            let stored = self.tree.value(node).ok_or(())?;
            let properties = stored
                .properties
                .iter()
                .map(|property| ComputedProperty {
                    id: property.id,
                    value: property.value.clone(),
                })
                .collect();
            computed_styles.push(ComputedStyleRecord { node, properties });

            let children = self.tree.children(node).ok_or(())?;
            pending.extend(children.iter().rev().copied());
        }
        if computed_styles.len() != node_count {
            return Err(());
        }

        Ok(HeadlessProjectionState {
            surface,
            computed_styles,
        })
    }

    pub(crate) fn rebuild_headless_projection(
        &mut self,
        config: &HeadlessRuntimeConfig,
    ) -> Result<(), ()> {
        let surface = self.headless.as_ref().ok_or(())?.surface;
        self.headless = Some(self.build_headless_projection(config, surface)?);
        Ok(())
    }
}
