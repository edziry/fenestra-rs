use std::fmt::Write as _;

use fenestra_ui_ir::prototype::{ComponentTypeId, PropertyId, TemplateNodeId};

use super::super::error::{ArtifactDecodeError, ArtifactDecodeErrorKind};
use super::super::path::{
    parse_fragment_path, parse_node_path, write_fragment_path, write_node_path,
};
use super::super::primitive::{parse_property_value, parse_u32, parse_u64, write_property_value};
use super::super::scan::ScannedLine;
use crate::case::{OperationIdV1, TransactionIdV1};
use crate::failure::ReplayFailureV1;
use crate::fingerprint::{
    FailureFingerprintKindV1, FailureFingerprintV1, FingerprintFieldV1, FingerprintLocationV1,
    FingerprintSummaryV1,
};
use crate::semantic::NormalizedChildGroupV1;
use crate::trace::CandidateRejectionV1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum FailureScopeV1 {
    Original,
    Minimized,
}

pub(super) struct ParsedFailureV1 {
    scope: FailureScopeV1,
    failure: ReplayFailureV1,
}

impl ParsedFailureV1 {
    pub(super) const fn scope(&self) -> FailureScopeV1 {
        self.scope
    }

    pub(super) const fn failure(&self) -> &ReplayFailureV1 {
        &self.failure
    }
}

pub(super) fn parse_failure_v1(
    line: &ScannedLine<'_>,
) -> Result<ParsedFailureV1, ArtifactDecodeError> {
    let fields = line.text.split('|').collect::<Vec<_>>();
    let [
        "failure",
        scope,
        transaction,
        operation,
        kind,
        location,
        field,
        expected,
        observed,
    ] = fields.as_slice()
    else {
        return Err(malformed(line.number));
    };
    let scope = parse_scope(scope, line.number)?;
    let transaction = TransactionIdV1::new(parse_u32(transaction, line.number)?);
    let operation = parse_optional_operation(operation, line.number)?;
    let kind = parse_kind(kind, line.number)?;
    if operation.is_some() && kind != FailureFingerprintKindV1::CandidateRejected {
        return Err(invalid_fingerprint(line.number));
    }
    let location = parse_location(location, line.number)?;
    let field = parse_field(field, line.number)?;
    let expected = parse_summary(expected, line.number)?;
    let observed = parse_summary(observed, line.number)?;
    let fingerprint = FailureFingerprintV1::from_parts(kind, location, field, expected, observed)
        .ok_or_else(|| invalid_fingerprint(line.number))?;
    Ok(ParsedFailureV1 {
        scope,
        failure: ReplayFailureV1::new(transaction, operation, fingerprint),
    })
}

pub(super) fn write_failure_v1(
    output: &mut String,
    scope: FailureScopeV1,
    failure: &ReplayFailureV1,
) {
    let _ = write!(
        output,
        "failure|{}|{}|",
        scope_word(scope),
        failure.transaction().get()
    );
    match failure.operation() {
        Some(operation) => {
            let _ = write!(output, "{}", operation.get());
        }
        None => output.push('-'),
    }
    let fingerprint = failure.fingerprint();
    let _ = write!(output, "|{}|", kind_word(fingerprint.kind()));
    write_location(output, fingerprint.location());
    let _ = write!(output, "|{}|", field_word(fingerprint.field()));
    write_summary(output, fingerprint.expected());
    output.push('|');
    write_summary(output, fingerprint.observed());
}

fn parse_scope(value: &str, line: u32) -> Result<FailureScopeV1, ArtifactDecodeError> {
    match value {
        "original" => Ok(FailureScopeV1::Original),
        "minimized" => Ok(FailureScopeV1::Minimized),
        _ => Err(malformed(line)),
    }
}

fn parse_optional_operation(
    value: &str,
    line: u32,
) -> Result<Option<OperationIdV1>, ArtifactDecodeError> {
    if value == "-" {
        Ok(None)
    } else {
        parse_u32(value, line).map(OperationIdV1::new).map(Some)
    }
}

fn parse_kind(value: &str, line: u32) -> Result<FailureFingerprintKindV1, ArtifactDecodeError> {
    match value {
        "candidate-rejected" => Ok(FailureFingerprintKindV1::CandidateRejected),
        "state-mismatch" => Ok(FailureFingerprintKindV1::StateMismatch),
        "identity-mismatch" => Ok(FailureFingerprintKindV1::IdentityMismatch),
        _ => Err(malformed(line)),
    }
}

fn parse_location(value: &str, line: u32) -> Result<FingerprintLocationV1, ArtifactDecodeError> {
    if value == "global" {
        Ok(FingerprintLocationV1::Global)
    } else if let Some(path) = value.strip_prefix("node:") {
        parse_node_path(path, line).map(FingerprintLocationV1::Node)
    } else if let Some(path) = value.strip_prefix("fragment:") {
        parse_fragment_path(path, line).map(FingerprintLocationV1::Fragment)
    } else {
        Err(malformed(line))
    }
}

fn parse_field(value: &str, line: u32) -> Result<FingerprintFieldV1, ArtifactDecodeError> {
    match value {
        "candidate-outcome" => Ok(FingerprintFieldV1::CandidateOutcome),
        "template" => Ok(FingerprintFieldV1::Template),
        "component" => Ok(FingerprintFieldV1::Component),
        "property" => Ok(FingerprintFieldV1::Property),
        "parent" => Ok(FingerprintFieldV1::Parent),
        "child-order" => Ok(FingerprintFieldV1::ChildOrder),
        "fragment-binding" => Ok(FingerprintFieldV1::FragmentBinding),
        "keyed-order" => Ok(FingerprintFieldV1::KeyedOrder),
        "node-count" => Ok(FingerprintFieldV1::NodeCount),
        "fragment-count" => Ok(FingerprintFieldV1::FragmentCount),
        "property-count" => Ok(FingerprintFieldV1::PropertyCount),
        "identity-lifecycle" => Ok(FingerprintFieldV1::IdentityLifecycle),
        _ => Err(malformed(line)),
    }
}

fn parse_summary(value: &str, line: u32) -> Result<FingerprintSummaryV1, ArtifactDecodeError> {
    match value {
        "none" => Ok(FingerprintSummaryV1::None),
        "binding:present" => Ok(FingerprintSummaryV1::BindingPresent),
        "binding:absent" => Ok(FingerprintSummaryV1::BindingAbsent),
        "kind:accept" => Ok(FingerprintSummaryV1::CandidateAccepted),
        "absent" => Ok(FingerprintSummaryV1::LifecycleAbsent),
        "preserved" => Ok(FingerprintSummaryV1::LifecyclePreserved),
        "fresh" => Ok(FingerprintSummaryV1::LifecycleFresh),
        "retired" => Ok(FingerprintSummaryV1::LifecycleRetired),
        "distinct" => Ok(FingerprintSummaryV1::LifecycleDistinct),
        "aliased" => Ok(FingerprintSummaryV1::LifecycleAliased),
        _ => parse_prefixed_summary(value, line),
    }
}

fn parse_prefixed_summary(
    value: &str,
    line: u32,
) -> Result<FingerprintSummaryV1, ArtifactDecodeError> {
    let (kind, payload) = value.split_once(':').ok_or_else(|| malformed(line))?;
    match kind {
        "count" => parse_u32(payload, line).map(FingerprintSummaryV1::Count),
        "template" => parse_u32(payload, line)
            .map(TemplateNodeId::new)
            .map(FingerprintSummaryV1::Template),
        "component" => parse_u32(payload, line)
            .map(ComponentTypeId::new)
            .map(FingerprintSummaryV1::Component),
        "property" => parse_property_summary(payload, line),
        "node" => parse_node_path(payload, line).map(FingerprintSummaryV1::Node),
        "nodes" => parse_list(payload, line, parse_node_path).map(FingerprintSummaryV1::Nodes),
        "children" => parse_list(payload, line, parse_child).map(FingerprintSummaryV1::Children),
        "keys" => parse_list(payload, line, parse_u64).map(FingerprintSummaryV1::Keys),
        "kind" => parse_rejection(payload, line).map(FingerprintSummaryV1::CandidateRejected),
        "binding" => Err(malformed(line)),
        _ => Err(malformed(line)),
    }
}

fn parse_property_summary(
    value: &str,
    line: u32,
) -> Result<FingerprintSummaryV1, ArtifactDecodeError> {
    let (property, value) = value.split_once(':').ok_or_else(|| malformed(line))?;
    Ok(FingerprintSummaryV1::Property(
        PropertyId::new(parse_u32(property, line)?),
        parse_property_value(value, line)?,
    ))
}

fn parse_child(value: &str, line: u32) -> Result<NormalizedChildGroupV1, ArtifactDecodeError> {
    if let Some(path) = value.strip_prefix("s:") {
        parse_node_path(path, line).map(NormalizedChildGroupV1::Static)
    } else if let Some(path) = value.strip_prefix("r:") {
        parse_fragment_path(path, line).map(NormalizedChildGroupV1::Region)
    } else {
        Err(malformed(line))
    }
}

fn parse_list<T>(
    value: &str,
    line: u32,
    parse: impl Fn(&str, u32) -> Result<T, ArtifactDecodeError>,
) -> Result<Vec<T>, ArtifactDecodeError> {
    if value == "-" {
        return Ok(Vec::new());
    }
    if value.is_empty() {
        return Err(noncanonical(line));
    }
    value
        .split(',')
        .map(|item| {
            if item.is_empty() {
                Err(noncanonical(line))
            } else {
                parse(item, line)
            }
        })
        .collect()
}

fn parse_rejection(value: &str, line: u32) -> Result<CandidateRejectionV1, ArtifactDecodeError> {
    match value {
        "capacity-operations" => Ok(CandidateRejectionV1::CapacityOperations),
        "capacity-structural" => Ok(CandidateRejectionV1::CapacityStructural),
        "capacity-live-nodes" => Ok(CandidateRejectionV1::CapacityLiveNodes),
        "capacity-live-fragments" => Ok(CandidateRejectionV1::CapacityLiveFragments),
        "capacity-live-properties" => Ok(CandidateRejectionV1::CapacityLiveProperties),
        "capacity-retained-generations" => Ok(CandidateRejectionV1::CapacityRetainedGenerations),
        "stale-base" => Ok(CandidateRejectionV1::StaleBase),
        "missing-node" => Ok(CandidateRejectionV1::MissingNode),
        "missing-fragment" => Ok(CandidateRejectionV1::MissingFragment),
        "missing-key" => Ok(CandidateRejectionV1::MissingKey),
        "duplicate-key" => Ok(CandidateRejectionV1::DuplicateKey),
        "unknown-property" => Ok(CandidateRejectionV1::UnknownProperty),
        "property-type-mismatch" => Ok(CandidateRejectionV1::PropertyTypeMismatch),
        "index-out-of-bounds" => Ok(CandidateRejectionV1::IndexOutOfBounds),
        "generation-exhausted" => Ok(CandidateRejectionV1::GenerationExhausted),
        "invariant-violation" => Ok(CandidateRejectionV1::InvariantViolation),
        _ => Err(malformed(line)),
    }
}

fn scope_word(scope: FailureScopeV1) -> &'static str {
    match scope {
        FailureScopeV1::Original => "original",
        FailureScopeV1::Minimized => "minimized",
    }
}

fn kind_word(kind: FailureFingerprintKindV1) -> &'static str {
    match kind {
        FailureFingerprintKindV1::CandidateRejected => "candidate-rejected",
        FailureFingerprintKindV1::StateMismatch => "state-mismatch",
        FailureFingerprintKindV1::IdentityMismatch => "identity-mismatch",
    }
}

fn field_word(field: FingerprintFieldV1) -> &'static str {
    match field {
        FingerprintFieldV1::CandidateOutcome => "candidate-outcome",
        FingerprintFieldV1::Template => "template",
        FingerprintFieldV1::Component => "component",
        FingerprintFieldV1::Property => "property",
        FingerprintFieldV1::Parent => "parent",
        FingerprintFieldV1::ChildOrder => "child-order",
        FingerprintFieldV1::FragmentBinding => "fragment-binding",
        FingerprintFieldV1::KeyedOrder => "keyed-order",
        FingerprintFieldV1::NodeCount => "node-count",
        FingerprintFieldV1::FragmentCount => "fragment-count",
        FingerprintFieldV1::PropertyCount => "property-count",
        FingerprintFieldV1::IdentityLifecycle => "identity-lifecycle",
    }
}

fn write_location(output: &mut String, location: &FingerprintLocationV1) {
    match location {
        FingerprintLocationV1::Global => output.push_str("global"),
        FingerprintLocationV1::Node(path) => {
            output.push_str("node:");
            write_node_path(output, path);
        }
        FingerprintLocationV1::Fragment(path) => {
            output.push_str("fragment:");
            write_fragment_path(output, path);
        }
    }
}

fn write_summary(output: &mut String, summary: &FingerprintSummaryV1) {
    match summary {
        FingerprintSummaryV1::None => output.push_str("none"),
        FingerprintSummaryV1::Count(value) => {
            let _ = write!(output, "count:{value}");
        }
        FingerprintSummaryV1::Template(value) => {
            let _ = write!(output, "template:{}", value.get());
        }
        FingerprintSummaryV1::Component(value) => {
            let _ = write!(output, "component:{}", value.get());
        }
        FingerprintSummaryV1::Property(property, value) => {
            let _ = write!(output, "property:{}:", property.get());
            write_property_value(output, value);
        }
        FingerprintSummaryV1::Node(path) => {
            output.push_str("node:");
            write_node_path(output, path);
        }
        FingerprintSummaryV1::Nodes(paths) => {
            output.push_str("nodes:");
            write_list(output, paths, write_node_path);
        }
        FingerprintSummaryV1::Children(children) => {
            output.push_str("children:");
            write_list(output, children, write_child);
        }
        FingerprintSummaryV1::Keys(keys) => {
            output.push_str("keys:");
            write_list(output, keys, |output, key| {
                let _ = write!(output, "{key}");
            });
        }
        FingerprintSummaryV1::BindingPresent => output.push_str("binding:present"),
        FingerprintSummaryV1::BindingAbsent => output.push_str("binding:absent"),
        FingerprintSummaryV1::CandidateAccepted => output.push_str("kind:accept"),
        FingerprintSummaryV1::CandidateRejected(rejection) => {
            let _ = write!(output, "kind:{}", rejection.code());
        }
        FingerprintSummaryV1::LifecycleAbsent => output.push_str("absent"),
        FingerprintSummaryV1::LifecyclePreserved => output.push_str("preserved"),
        FingerprintSummaryV1::LifecycleFresh => output.push_str("fresh"),
        FingerprintSummaryV1::LifecycleRetired => output.push_str("retired"),
        FingerprintSummaryV1::LifecycleDistinct => output.push_str("distinct"),
        FingerprintSummaryV1::LifecycleAliased => output.push_str("aliased"),
    }
}

fn write_child(output: &mut String, child: &NormalizedChildGroupV1) {
    match child {
        NormalizedChildGroupV1::Static(path) => {
            output.push_str("s:");
            write_node_path(output, path);
        }
        NormalizedChildGroupV1::Region(path) => {
            output.push_str("r:");
            write_fragment_path(output, path);
        }
    }
}

fn write_list<T>(output: &mut String, values: &[T], mut write_value: impl FnMut(&mut String, &T)) {
    if values.is_empty() {
        output.push('-');
        return;
    }
    for (index, value) in values.iter().enumerate() {
        if index != 0 {
            output.push(',');
        }
        write_value(output, value);
    }
}

fn malformed(line: u32) -> ArtifactDecodeError {
    ArtifactDecodeError::at(ArtifactDecodeErrorKind::MalformedRecord, line)
}

fn noncanonical(line: u32) -> ArtifactDecodeError {
    ArtifactDecodeError::at(ArtifactDecodeErrorKind::NonCanonicalValue, line)
}

fn invalid_fingerprint(line: u32) -> ArtifactDecodeError {
    ArtifactDecodeError::at(ArtifactDecodeErrorKind::InvalidFingerprint, line)
}
