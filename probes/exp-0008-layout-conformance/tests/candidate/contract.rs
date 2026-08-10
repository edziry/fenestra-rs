use fenestra_ui_exp_0008_layout_conformance::prototype::TaffyStackEngineV1;
use fenestra_ui_layout::prototype::{
    LayoutEngineV1, LayoutErrorKindV1, LayoutErrorLocationV1, LayoutInputErrorKindV1,
    LayoutInputV1, compute_layout_v1,
};

use super::support::{LIMITS, viewport};

#[test]
fn adapter_is_a_stateless_candidate_neutral_layout_engine() {
    fn assert_layout_engine<T: LayoutEngineV1>() {}

    assert_layout_engine::<TaffyStackEngineV1>();
    assert_eq!(std::mem::size_of::<TaffyStackEngineV1>(), 0);
    assert!(!std::mem::needs_drop::<TaffyStackEngineV1>());

    let first = TaffyStackEngineV1::new();
    let second = TaffyStackEngineV1::new();
    assert_eq!(std::mem::size_of_val(&first), 0);
    assert_eq!(std::mem::size_of_val(&second), 0);
}

#[test]
fn invalid_core_input_is_preserved_as_a_core_error() {
    let error = compute_layout_v1(
        &TaffyStackEngineV1::new(),
        LayoutInputV1::new(viewport(0, 0), &[]),
        LIMITS,
    )
    .expect_err("empty core input must fail before candidate work");

    assert_eq!(
        error.kind(),
        LayoutErrorKindV1::Input(LayoutInputErrorKindV1::EmptyInput)
    );
    assert_eq!(error.location(), LayoutErrorLocationV1::Input);
}
