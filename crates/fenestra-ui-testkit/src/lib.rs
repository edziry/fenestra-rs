#![forbid(unsafe_code)]

//! Deterministic test support for the experimental Fenestra runtime.
//!
//! Product crates must not depend on this package.

mod error;
mod fixture;
mod model;
mod observe;
mod semantic;

/// Unstable cross-crate surface used only by unpublished feasibility probes.
#[doc(hidden)]
pub mod prototype {
    pub use crate::error::{HarnessError, HarnessErrorKind, HarnessLimitKind};
    pub use crate::fixture::{HarnessLimitsV1, ReplayConfigV1, RuntimeOracleFixtureV1};
    pub use crate::model::{DesiredStateV1, clean_rebuild_v1};
    pub use crate::observe::observe_snapshot_v1;
    pub use crate::semantic::{
        FragmentPathV1, NodePathV1, NormalizedChildGroupV1, NormalizedFragmentV1,
        NormalizedMemberV1, NormalizedNodeV1, NormalizedPropertyV1, NormalizedStateV1,
        PathSegmentV1,
    };
}
