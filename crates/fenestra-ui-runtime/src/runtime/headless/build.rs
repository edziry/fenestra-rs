use std::collections::HashSet;

use fenestra_ui_ir::prototype::{
    ChildFactory, InputPolicy, PropertyId, PropertyValue, TemplateFactory, ValidatedConstruction,
    ValidatedStyleProgram, ValueType,
};

use super::types::{
    ComputedProperty, ComputedStyleRecord, GeometryRecord, HeadlessProjectionState,
    HeadlessRuntimeConfig, HitRegionRecord, SceneRectangleRecord, SemanticRecord,
};
use super::{
    HeadlessProjectionErrorKind, HeadlessProjectionLimitKind, HeadlessProjectionSpec, HeadlessRect,
    HeadlessSemanticAction, HeadlessSemanticRole, HeadlessSurface,
};
use crate::logical_tree::NodeId;
use crate::runtime::state::{RuntimeNode, RuntimeState};

#[derive(Clone, Copy)]
struct AuthoredTemplate<'a> {
    factory: TemplateFactory<'a>,
    under_region: bool,
}

#[derive(Clone, Copy)]
struct ProjectionFrame {
    node: NodeId,
    bounds: HeadlessRect,
    clip: HeadlessRect,
    visible: bool,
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
        let root_node = self
            .tree
            .value(root)
            .ok_or(HeadlessProjectionErrorKind::InvariantViolation)?;
        let root_bounds = HeadlessRect::new(
            0,
            0,
            scalar_property(root_node, config.spec.width())?,
            scalar_property(root_node, config.spec.height())?,
        );
        let surface_bounds = HeadlessRect::new(0, 0, surface.width(), surface.height());
        let mut pending = Vec::with_capacity(node_count);
        pending.push(ProjectionFrame {
            node: root,
            bounds: root_bounds,
            clip: intersect(root_bounds, surface_bounds)?,
            visible: bool_property(root_node, config.spec.visible())?,
        });
        let mut computed_styles = Vec::with_capacity(node_count);
        let mut geometry = Vec::with_capacity(node_count);
        let mut semantics = Vec::with_capacity(1);
        let mut hit_regions = Vec::with_capacity(node_count);
        let mut scene_rectangles = Vec::with_capacity(node_count);
        while let Some(frame) = pending.pop() {
            let stored = self
                .tree
                .value(frame.node)
                .ok_or(HeadlessProjectionErrorKind::InvariantViolation)?;
            let properties = stored
                .properties
                .iter()
                .map(|property| ComputedProperty {
                    id: property.id,
                    value: property.value.clone(),
                })
                .collect();
            computed_styles.push(ComputedStyleRecord {
                node: frame.node,
                properties,
            });
            geometry.push(GeometryRecord {
                node: frame.node,
                bounds: frame.bounds,
                clip: frame.clip,
            });

            if frame.visible && frame.clip.is_non_empty() {
                if stored.template == config.spec.semantic_template() {
                    semantics.push(SemanticRecord {
                        node: frame.node,
                        role: HeadlessSemanticRole::Control,
                        label: config.spec.semantic_label(),
                        action: HeadlessSemanticAction::Activate,
                    });
                }
                if input_property(stored, config.spec.input())? == InputPolicy::Accept {
                    hit_regions.push(HitRegionRecord {
                        node: frame.node,
                        clip: frame.clip,
                    });
                }
                scene_rectangles.push(SceneRectangleRecord {
                    node: frame.node,
                    rectangle: frame.clip,
                    color: color_property(stored, config.spec.color())?,
                });
            }

            let children = self
                .tree
                .children(frame.node)
                .ok_or(HeadlessProjectionErrorKind::InvariantViolation)?;
            let mut cursor = frame.bounds.y();
            let mut child_frames = Vec::with_capacity(children.len());
            for child in children {
                if self.tree.parent(*child) != Some(frame.node) {
                    return Err(HeadlessProjectionErrorKind::InvariantViolation);
                }
                let child_node = self
                    .tree
                    .value(*child)
                    .ok_or(HeadlessProjectionErrorKind::InvariantViolation)?;
                let height = scalar_property(child_node, config.spec.height())?;
                let bounds = HeadlessRect::new(
                    frame.bounds.x(),
                    cursor,
                    scalar_property(child_node, config.spec.width())?.min(frame.bounds.width()),
                    height,
                );
                child_frames.push(ProjectionFrame {
                    node: *child,
                    bounds,
                    clip: intersect(bounds, frame.clip)?,
                    visible: frame.visible && bool_property(child_node, config.spec.visible())?,
                });
                cursor = cursor
                    .checked_add(height)
                    .ok_or(HeadlessProjectionErrorKind::ArithmeticExhausted)?;
            }
            pending.extend(child_frames.into_iter().rev());
        }
        if computed_styles.len() != node_count || geometry.len() != node_count {
            return Err(HeadlessProjectionErrorKind::InvariantViolation);
        }

        Ok(HeadlessProjectionState {
            surface,
            computed_styles,
            geometry,
            semantics,
            hit_regions,
            scene_rectangles,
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

fn property(
    node: &RuntimeNode,
    property: PropertyId,
) -> Result<&PropertyValue, HeadlessProjectionErrorKind> {
    node.properties
        .iter()
        .find(|candidate| candidate.id == property)
        .map(|candidate| &candidate.value)
        .ok_or(HeadlessProjectionErrorKind::InvariantViolation)
}

fn scalar_property(
    node: &RuntimeNode,
    property_id: PropertyId,
) -> Result<i32, HeadlessProjectionErrorKind> {
    match property(node, property_id)? {
        PropertyValue::ScalarI32(value) => Ok(*value),
        _ => Err(HeadlessProjectionErrorKind::InvariantViolation),
    }
}

fn bool_property(
    node: &RuntimeNode,
    property_id: PropertyId,
) -> Result<bool, HeadlessProjectionErrorKind> {
    match property(node, property_id)? {
        PropertyValue::Bool(value) => Ok(*value),
        _ => Err(HeadlessProjectionErrorKind::InvariantViolation),
    }
}

fn color_property(
    node: &RuntimeNode,
    property_id: PropertyId,
) -> Result<[u8; 4], HeadlessProjectionErrorKind> {
    match property(node, property_id)? {
        PropertyValue::Rgba8(value) => Ok(*value),
        _ => Err(HeadlessProjectionErrorKind::InvariantViolation),
    }
}

fn input_property(
    node: &RuntimeNode,
    property_id: PropertyId,
) -> Result<InputPolicy, HeadlessProjectionErrorKind> {
    match property(node, property_id)? {
        PropertyValue::InputPolicy(value) => Ok(*value),
        _ => Err(HeadlessProjectionErrorKind::InvariantViolation),
    }
}

fn intersect(
    first: HeadlessRect,
    second: HeadlessRect,
) -> Result<HeadlessRect, HeadlessProjectionErrorKind> {
    let x = first.x().max(second.x());
    let y = first.y().max(second.y());
    let right =
        rectangle_end(first.x(), first.width())?.min(rectangle_end(second.x(), second.width())?);
    let bottom =
        rectangle_end(first.y(), first.height())?.min(rectangle_end(second.y(), second.height())?);
    let width = if right <= x {
        0
    } else {
        right
            .checked_sub(x)
            .ok_or(HeadlessProjectionErrorKind::ArithmeticExhausted)?
    };
    let height = if bottom <= y {
        0
    } else {
        bottom
            .checked_sub(y)
            .ok_or(HeadlessProjectionErrorKind::ArithmeticExhausted)?
    };
    Ok(HeadlessRect::new(x, y, width, height))
}

fn rectangle_end(origin: i32, extent: i32) -> Result<i32, HeadlessProjectionErrorKind> {
    origin
        .checked_add(extent)
        .ok_or(HeadlessProjectionErrorKind::ArithmeticExhausted)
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
