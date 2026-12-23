//! The steps of `cargo xtask test --tier <tier>`.

use crate::cli::Tier;
use crate::steps::{self, Step};

/// The steps `tier` runs.
///
/// # Errors
///
/// `[ci.steps]`'s refusal, for the unit tier, which holds an optional
/// step (`steps_applies.rs`).
pub fn steps(tier: Tier) -> Result<Vec<Step>, String> {
    match tier {
        Tier::Unit => steps::unit_tests(),
        Tier::Gpu => Ok(steps::gpu_tests()),
        Tier::Host => Ok(steps::host_tests()),
        Tier::SdkHost => Ok(steps::sdk_host_tests()),
        Tier::Pmu => Ok(steps::pmu_tests()),
    }
}
