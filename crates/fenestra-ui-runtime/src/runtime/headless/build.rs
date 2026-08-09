use std::collections::HashSet;

use fenestra_ui_ir::prototype::{
    ChildFactory, PropertyId, PropertyValue, TemplateFactory, ValidatedConstruction,
    ValidatedStyleProgram, ValueType,
};

use super::types::{
    ComputedProperty, ComputedStyleRecord, HeadlessProjectionState, HeadlessRuntimeConfig,
};
use super::{
    HeadlessProjectionErrorKind, HeadlessProjectionLimitKind, HeadlessProjectionSpec,
    HeadlessSurface,
};
use crate::runtime::state::RuntimeState;

#[derive(Clone, Copy)]
struct AuthoredTemplate<'a> {
    factory: TemplateFactory<'a>,
    under_region: bool,
}

impl HeadlessRuntimeConfig {
    pub(crate) fn new(
        style: ValidatedStyleProgram,
        spec: HeadlessProjectionSpec,
        surface: HeadlessSurface,
    ) -> Result<Self, HeadlessProjectionErrorKind> {
        validate_specification(style.construction(), spec, surface)?;
        Ok(Self { style, spec })
    }

    pub(crate) const fn computed_style_capacity(&self) -> usize {
        self.spec.capacity().computed_styles()
    }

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
    ) -> Result<HeadlessProjectionState, HeadlessProjectionErrorKind> {
        let node_count = self.tree.len();
        if node_count > config.spec.capacity().computed_styles() {
            return Err(HeadlessProjectionErrorKind::CapacityExceeded(
                HeadlessProjectionLimitKind::ComputedStyles,
            ));
        }

        let root = self
            .tree
            .root()
            .ok_or(HeadlessProjectionErrorKind::InvariantViolation)?;
        let mut pending = Vec::with_capacity(node_count);
        pending.push(root);
        let mut computed_styles = Vec::with_capacity(node_count);
        while let Some(node) = pending.pop() {
            let stored = self
                .tree
                .value(node)
                .ok_or(HeadlessProjectionErrorKind::InvariantViolation)?;
            let properties = stored
                .properties
                .iter()
                .map(|property| ComputedProperty {
                    id: property.id,
                    value: property.value.clone(),
                })
                .collect();
            computed_styles.push(ComputedStyleRecord { node, properties });

            let children = self
                .tree
                .children(node)
                .ok_or(HeadlessProjectionErrorKind::InvariantViolation)?;
            pending.extend(children.iter().rev().copied());
        }
        if computed_styles.len() != node_count {
            return Err(HeadlessProjectionErrorKind::InvariantViolation);
        }

        Ok(HeadlessProjectionState {
            surface,
            computed_styles,
        })
    }

    pub(crate) fn rebuild_headless_projection(
        &mut self,
        config: &HeadlessRuntimeConfig,
    ) -> Result<(), HeadlessProjectionErrorKind> {
        let surface = self
            .headless
            .as_ref()
            .ok_or(HeadlessProjectionErrorKind::InvariantViolation)?
            .surface;
        self.headless = Some(self.build_headless_projection(config, surface)?);
        Ok(())
    }
}

fn validate_specification(
    construction: &ValidatedConstruction,
    spec: HeadlessProjectionSpec,
    surface: HeadlessSurface,
) -> Result<(), HeadlessProjectionErrorKind> {
    if construction.template(spec.semantic_template()).is_none() {
        return Err(HeadlessProjectionErrorKind::MissingSpecificationTargetOrProperty);
    }
    let authored = collect_authored_templates(construction)?;
    let properties = [
        spec.width(),
        spec.height(),
        spec.color(),
        spec.visible(),
        spec.input(),
    ];
    for entry in &authored {
        for property in properties {
            if entry.factory.component().property(property).is_none() {
                return Err(HeadlessProjectionErrorKind::MissingSpecificationTargetOrProperty);
            }
        }
    }

    let typed_properties = [
        (spec.width(), ValueType::ScalarI32),
        (spec.height(), ValueType::ScalarI32),
        (spec.color(), ValueType::Rgba8),
        (spec.visible(), ValueType::Bool),
        (spec.input(), ValueType::InputPolicy),
    ];
    for entry in &authored {
        for (property, expected) in typed_properties {
            if entry
                .factory
                .component()
                .property(property)
                .is_none_or(|declared| declared.value_type() != expected)
            {
                return Err(HeadlessProjectionErrorKind::PropertyTypeMismatch);
            }
        }
    }

    let mut semantic = authored
        .iter()
        .filter(|entry| entry.factory.id() == spec.semantic_template());
    let Some(target) = semantic.next() else {
        return Err(HeadlessProjectionErrorKind::InvalidSemanticTemplate);
    };
    if target.under_region || semantic.next().is_some() {
        return Err(HeadlessProjectionErrorKind::InvalidSemanticTemplate);
    }
    if surface.width() < 0 || surface.height() < 0 {
        return Err(HeadlessProjectionErrorKind::InvalidSurface);
    }
    Ok(())
}

fn collect_authored_templates(
    construction: &ValidatedConstruction,
) -> Result<Vec<AuthoredTemplate<'_>>, HeadlessProjectionErrorKind> {
    let mut authored = Vec::new();
    let mut seen = HashSet::new();
    let mut pending = vec![AuthoredTemplate {
        factory: construction.root_factory(),
        under_region: false,
    }];
    while let Some(entry) = pending.pop() {
        if !seen.insert(entry.factory.id()) {
            return Err(HeadlessProjectionErrorKind::InvariantViolation);
        }
        let children = entry.factory.children().collect::<Vec<_>>();
        authored.push(entry);
        for child in children.into_iter().rev() {
            pending.push(match child {
                ChildFactory::Static { template, .. } => AuthoredTemplate {
                    factory: template,
                    under_region: entry.under_region,
                },
                ChildFactory::Region { region, .. } => AuthoredTemplate {
                    factory: region.repeat_body(),
                    under_region: true,
                },
            });
        }
    }
    Ok(authored)
}
