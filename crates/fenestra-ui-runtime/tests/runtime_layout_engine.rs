mod support;

use std::panic::{RefUnwindSafe, UnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use fenestra_ui_ir::prototype::{PropertyValue, ValidatedStyleProgram};
use fenestra_ui_layout::prototype::{
    LayoutAxisV1, LayoutDimensionV1, LayoutEngineErrorV1, LayoutEngineV1, LayoutNodeKeyV1,
    LayoutNodeV1, LayoutOutputV1, LayoutPaddingV1, LayoutStyleV1, LayoutViewportV1,
    ReferenceStackEngineV1, ValidatedLayoutInputV1,
};
use fenestra_ui_runtime::prototype::UiRuntime;

use support::headless::{
    CONTAINER, CONTROL, ROOT, WIDTH, exact_style, exact_style_with, runtime_capacity,
};
use support::headless_spec::{HeadlessSpecBuilder, surface};

#[derive(Clone, Debug, Eq, PartialEq)]
struct CapturedLayoutInputV1 {
    viewport: LayoutViewportV1,
    nodes: Vec<LayoutNodeV1>,
}

#[derive(Default)]
struct SpyState {
    calls: AtomicUsize,
    inputs: Mutex<Vec<CapturedLayoutInputV1>>,
}

struct SpyEngineV1 {
    state: Arc<SpyState>,
}

impl SpyEngineV1 {
    fn new(state: Arc<SpyState>) -> Self {
        Self { state }
    }
}

impl LayoutEngineV1 for SpyEngineV1 {
    fn compute(
        &self,
        input: ValidatedLayoutInputV1<'_>,
    ) -> Result<LayoutOutputV1, LayoutEngineErrorV1> {
        self.state.calls.fetch_add(1, Ordering::SeqCst);
        self.state
            .inputs
            .lock()
            .expect("spy capture should not be poisoned")
            .push(CapturedLayoutInputV1 {
                viewport: input.viewport(),
                nodes: input.nodes().to_vec(),
            });
        ReferenceStackEngineV1::new().compute(input)
    }
}

fn initialize_with_spy(style: ValidatedStyleProgram) -> (UiRuntime, Arc<SpyState>) {
    let state = Arc::new(SpyState::default());
    let runtime = UiRuntime::new_headless_with_layout_engine(
        style,
        HeadlessSpecBuilder::new().build(),
        surface(),
        runtime_capacity(),
        Box::new(SpyEngineV1::new(Arc::clone(&state))),
    )
    .expect("injected headless runtime should initialize");
    (runtime, state)
}

fn only_input(state: &SpyState) -> CapturedLayoutInputV1 {
    assert_eq!(state.calls.load(Ordering::SeqCst), 1);
    let inputs = state
        .inputs
        .lock()
        .expect("spy capture should not be poisoned");
    assert_eq!(inputs.len(), 1);
    inputs[0].clone()
}

const fn dimension(preferred: i32, maximum: i32) -> LayoutDimensionV1 {
    LayoutDimensionV1::new(0, preferred, maximum)
}

const fn node(
    key: u32,
    parent: Option<u32>,
    width: LayoutDimensionV1,
    height: LayoutDimensionV1,
) -> LayoutNodeV1 {
    LayoutNodeV1::new(
        LayoutNodeKeyV1::new(key),
        match parent {
            Some(parent) => Some(LayoutNodeKeyV1::new(parent)),
            None => None,
        },
        LayoutStyleV1::new(
            LayoutAxisV1::Column,
            width,
            height,
            LayoutPaddingV1::new(0, 0, 0, 0),
            0,
        ),
    )
}

fn assert_runtime_auto_traits<T>()
where
    T: Send + Sync + Unpin + UnwindSafe + RefUnwindSafe,
{
}

#[test]
fn injected_layout_engine_preserves_runtime_auto_traits() {
    assert_runtime_auto_traits::<UiRuntime>();
}

#[test]
fn initialization_invokes_injected_engine_once_with_exact_mapped_input() {
    let (_runtime, state) = initialize_with_spy(exact_style());
    let captured = only_input(&state);

    assert_eq!(captured.viewport, LayoutViewportV1::new(120, 90));
    assert_eq!(
        captured.nodes,
        vec![
            node(0, None, dimension(100, 100), dimension(80, 80)),
            node(1, Some(0), dimension(80, 100), dimension(50, 50)),
            node(2, Some(1), dimension(30, 80), dimension(10, 10)),
            node(3, Some(1), dimension(40, 80), dimension(12, 12)),
            node(4, Some(1), dimension(40, 80), dimension(12, 12)),
        ]
    );
}

#[test]
fn child_width_maximum_uses_the_resolved_parent_width() {
    let style = exact_style_with(vec![
        (ROOT, WIDTH, PropertyValue::ScalarI32(50)),
        (CONTAINER, WIDTH, PropertyValue::ScalarI32(80)),
        (CONTROL, WIDTH, PropertyValue::ScalarI32(70)),
    ]);
    let (_runtime, state) = initialize_with_spy(style);
    let captured = only_input(&state);

    assert_eq!(captured.nodes.len(), 5);
    assert_eq!(captured.nodes[0].style().width(), dimension(50, 50));
    assert_eq!(captured.nodes[1].style().width(), dimension(80, 50));
    assert_eq!(captured.nodes[2].style().width(), dimension(70, 50));
}

#[test]
fn default_headless_constructor_remains_the_baseline_control() {
    let runtime = UiRuntime::new_headless(
        exact_style(),
        HeadlessSpecBuilder::new().build(),
        surface(),
        runtime_capacity(),
    )
    .expect("default headless runtime should initialize");

    assert_eq!(
        runtime
            .committed()
            .headless_projection()
            .expect("headless projection should exist")
            .geometry_count(),
        5
    );
}
