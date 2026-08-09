mod build;
mod spec;
mod types;
mod view;

pub use spec::{
    HeadlessProjectionCapacity, HeadlessProjectionErrorKind, HeadlessProjectionLimitKind,
    HeadlessProjectionSpec, HeadlessSurface,
};
pub use view::{ComputedStyleView, HeadlessProjectionView};

pub(crate) use types::{HeadlessProjectionState, HeadlessRuntimeConfig};
