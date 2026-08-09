#[path = "headless/fixture_support.rs"]
mod fixture_support;
#[path = "headless/spine_lifecycle.rs"]
mod lifecycle;
#[path = "headless/platform_support.rs"]
mod platform_support;
#[path = "headless/spine_script.rs"]
mod script;
#[path = "headless/spine_support.rs"]
mod support;

#[test]
fn registered_headless_scheduler_script_runs_ticks_zero_through_nineteen() {
    script::run();
}
