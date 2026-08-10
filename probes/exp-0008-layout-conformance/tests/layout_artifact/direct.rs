#[path = "direct/faults.rs"]
mod faults;

use self::faults::{apply_fault, direct_faults};
use fenestra_ui_exp_0008_layout_conformance::prototype::{
    TaffyStackEngineV1, compare_layout_records_v1, registered_layout_corpus_v1,
};
use fenestra_ui_layout::prototype::{
    LayoutInputV1, LayoutNodeV1, LayoutRecordV1, LayoutViewportV1, REGISTERED_LAYOUT_LIMITS_V1,
    ReferenceStackEngineV1, compute_layout_v1,
};

const CASE_NAMES: [&str; 23] = [
    "single-fixed-root",
    "column-two",
    "row-two",
    "nested-row-in-column",
    "asymmetric-padding",
    "column-gap-three",
    "row-gap-three",
    "clamp-below",
    "clamp-above",
    "mixed-constraints-padding",
    "main-axis-overflow",
    "cross-axis-overflow",
    "padding-equal-box",
    "zero-width-child",
    "zero-height-gap",
    "zero-width-viewport",
    "zero-height-viewport",
    "zero-by-zero-viewport",
    "large-integer-padding-gap",
    "node-ceiling",
    "child-ceiling",
    "depth-ceiling",
    "registered-runtime-fixture",
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct DirectArtifactV1 {
    cases: Vec<DirectCaseV1>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct DirectCaseV1 {
    name: String,
    viewport: LayoutViewportV1,
    input: Vec<LayoutNodeV1>,
    outputs: Vec<DirectOutputV1>,
    classification: DirectClassificationV1,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct DirectOutputV1 {
    oracle: LayoutRecordV1,
    reference: LayoutRecordV1,
    candidate: LayoutRecordV1,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DirectClassificationV1 {
    Pass,
    Adapt,
    Stop,
}

impl DirectClassificationV1 {
    const ALL: [Self; 3] = [Self::Pass, Self::Adapt, Self::Stop];
}

pub(super) fn assert_direct_artifact_contract() {
    let canonical = build_direct_artifact();
    assert_canonical_model(&canonical);
    assert_eq!(canonical, build_direct_artifact());

    let retained_model = canonical.clone();
    let canonical_slice = render_direct_artifact_v1(&canonical);
    let retained_slice = canonical_slice.clone();
    let mut fault_slices = Vec::new();
    for fault in direct_faults() {
        let mut changed = canonical.clone();
        apply_fault(&mut changed, fault);
        assert_ne!(changed, canonical, "{fault:?} must change the typed model");
        fault_slices.push((fault, render_direct_artifact_v1(&changed)));
        assert_eq!(
            canonical, retained_model,
            "{fault:?} changed the source model"
        );
        assert_eq!(
            canonical_slice, retained_slice,
            "{fault:?} changed a prior slice"
        );
    }

    assert!(
        !canonical_slice.is_empty(),
        "the direct artifact renderer scaffold must stop returning an empty slice"
    );
    for (fault, slice) in fault_slices {
        assert_ne!(
            slice, canonical_slice,
            "{fault:?} must re-encode differently"
        );
    }
}

fn render_direct_artifact_v1(_model: &DirectArtifactV1) -> Vec<u8> {
    Vec::new()
}

fn build_direct_artifact() -> DirectArtifactV1 {
    let reference = ReferenceStackEngineV1::new();
    let candidate = TaffyStackEngineV1::new();
    let cases = registered_layout_corpus_v1()
        .into_iter()
        .map(|registered| {
            let input_nodes = registered.nodes().to_vec();
            let oracle = registered.expected_records().to_vec();
            let input = LayoutInputV1::new(registered.viewport(), &input_nodes);
            let reference = compute_layout_v1(&reference, input, REGISTERED_LAYOUT_LIMITS_V1)
                .unwrap_or_else(|error| {
                    panic!("{}: reference failed: {error:?}", registered.name())
                });
            let candidate = compute_layout_v1(&candidate, input, REGISTERED_LAYOUT_LIMITS_V1)
                .unwrap_or_else(|error| {
                    panic!("{}: candidate failed: {error:?}", registered.name())
                });
            assert_lane_match(registered.name(), "reference", &oracle, reference.records());
            assert_lane_match(registered.name(), "candidate", &oracle, candidate.records());
            assert_lane_match(
                registered.name(),
                "cross-lane",
                reference.records(),
                candidate.records(),
            );
            assert_eq!(
                registered.nodes(),
                input_nodes,
                "{}: input changed",
                registered.name()
            );
            let outputs = oracle
                .into_iter()
                .zip(reference.records().iter().copied())
                .zip(candidate.records().iter().copied())
                .map(|((oracle, reference), candidate)| DirectOutputV1 {
                    oracle,
                    reference,
                    candidate,
                })
                .collect();
            DirectCaseV1 {
                name: registered.name().to_owned(),
                viewport: registered.viewport(),
                input: input_nodes,
                outputs,
                classification: DirectClassificationV1::Pass,
            }
        })
        .collect();
    DirectArtifactV1 { cases }
}

fn assert_lane_match(
    case: &str,
    lane: &str,
    expected: &[LayoutRecordV1],
    actual: &[LayoutRecordV1],
) {
    assert_eq!(actual.len(), expected.len(), "{case}: {lane} count");
    assert!(
        compare_layout_records_v1(expected, actual).is_none(),
        "{case}: {lane} order or field mismatch"
    );
}

fn assert_canonical_model(model: &DirectArtifactV1) {
    assert_eq!(
        DirectClassificationV1::ALL,
        [
            DirectClassificationV1::Pass,
            DirectClassificationV1::Adapt,
            DirectClassificationV1::Stop,
        ]
    );
    assert_eq!(model.cases.len(), CASE_NAMES.len());
    assert_eq!(
        model
            .cases
            .iter()
            .map(|case| case.name.as_str())
            .collect::<Vec<_>>(),
        CASE_NAMES
    );
    assert_eq!(
        model
            .cases
            .iter()
            .map(|case| case.input.len())
            .sum::<usize>(),
        120
    );
    assert_eq!(
        model
            .cases
            .iter()
            .map(|case| case.outputs.len())
            .sum::<usize>(),
        120
    );
    for case in &model.cases {
        assert_eq!(
            case.input.len(),
            case.outputs.len(),
            "{}: row count",
            case.name
        );
        assert_eq!(case.classification, DirectClassificationV1::Pass);
        for (node, output) in case.input.iter().zip(&case.outputs) {
            assert_eq!(
                output.oracle.key(),
                node.key(),
                "{}: output order",
                case.name
            );
            assert_eq!(output.reference, output.oracle, "{}: reference", case.name);
            assert_eq!(output.candidate, output.oracle, "{}: candidate", case.name);
        }
    }
}
