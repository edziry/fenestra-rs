use std::panic::{RefUnwindSafe, UnwindSafe};

use crate::error::{
    LayoutEngineErrorKindV1, LayoutEngineErrorV1, LayoutErrorLocationV1, LayoutErrorV1,
    LayoutInputErrorKindV1,
};
use crate::limits::LayoutLimitsV1;
use crate::model::{LayoutInputV1, LayoutNodeV1, LayoutOutputV1, LayoutViewportV1};
use crate::vocabulary::LayoutExtentV1;

/// Opaque proof that the currently implemented viewport preflight accepted one
/// borrowed input.
///
/// Full topology and field validation is reserved for the immediately
/// following contract slice. Candidate adapters are not admitted before it.
#[derive(Clone, Copy)]
pub struct ValidatedLayoutInputV1<'a> {
    input: LayoutInputV1<'a>,
}

impl<'a> ValidatedLayoutInputV1<'a> {
    const fn new(input: LayoutInputV1<'a>) -> Self {
        Self { input }
    }

    /// Returns the preflighted present logical viewport.
    #[must_use]
    pub const fn viewport(self) -> LayoutViewportV1 {
        self.input.viewport()
    }

    /// Returns raw nodes; the next contract slice validates authored preorder.
    #[must_use]
    pub const fn nodes(self) -> &'a [LayoutNodeV1] {
        self.input.nodes()
    }
}

/// Call-local candidate-neutral layout computation boundary.
pub trait LayoutEngineV1: Send + Sync + Unpin + UnwindSafe + RefUnwindSafe + 'static {
    /// Computes one owned raw output from the currently preflighted input.
    fn compute(
        &self,
        input: ValidatedLayoutInputV1<'_>,
    ) -> Result<LayoutOutputV1, LayoutEngineErrorV1>;
}

/// Preflights the viewport, invokes one engine, and returns its owned raw
/// output.
///
/// Additional topology and output checks are introduced only with their own
/// executable contract tests.
pub fn compute_layout_v1<E: LayoutEngineV1 + ?Sized>(
    engine: &E,
    input: LayoutInputV1<'_>,
    _limits: LayoutLimitsV1,
) -> Result<LayoutOutputV1, LayoutErrorV1> {
    let viewport = input.viewport();
    if viewport.width() < 0 {
        return Err(LayoutErrorV1::input(
            LayoutInputErrorKindV1::NegativeViewport(LayoutExtentV1::Width),
            LayoutErrorLocationV1::Viewport,
        ));
    }
    if viewport.height() < 0 {
        return Err(LayoutErrorV1::input(
            LayoutInputErrorKindV1::NegativeViewport(LayoutExtentV1::Height),
            LayoutErrorLocationV1::Viewport,
        ));
    }

    engine
        .compute(ValidatedLayoutInputV1::new(input))
        .map_err(LayoutErrorV1::from_engine)
}

/// Owned integer reference engine reserved for the version-1 stack contract.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReferenceStackEngineV1;

impl ReferenceStackEngineV1 {
    /// Creates the stateless reference engine.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl LayoutEngineV1 for ReferenceStackEngineV1 {
    fn compute(
        &self,
        _input: ValidatedLayoutInputV1<'_>,
    ) -> Result<LayoutOutputV1, LayoutEngineErrorV1> {
        Err(LayoutEngineErrorV1::new(
            LayoutEngineErrorKindV1::InvariantViolation,
            LayoutErrorLocationV1::Input,
        ))
    }
}
