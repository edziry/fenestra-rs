mod clock;
mod platform;
mod renderer;

pub use clock::{FakeClockDomainV1, FakeClockErrorKindV1, FakeClockErrorV1, FakeClockV1};
pub use platform::{
    FakeCallbackDepthV1, FakeCallbackMutationV1, FakeCallbackReportV1, FakeCallbackScriptV1,
    FakeFrameReadyDeliveryV1, FakePlatformErrorKindV1, FakePlatformErrorV1, FakePlatformV1,
};
pub use renderer::{
    FakeControlDeliveryV1, FakeRendererCapacityV1, FakeRendererErrorKindV1, FakeRendererErrorV1,
    FakeRendererModeV1, FakeRendererOfferOutcomeV1, FakeRendererStatsV1, FakeRendererV1,
    SyntheticResourceIdV1, SyntheticResourceUseV1,
};
