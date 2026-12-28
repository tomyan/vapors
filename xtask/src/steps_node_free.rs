//! The steps that build vapors-elements and the gui-bench app with
//! E712's proof feature `e712-node-free`, and with its diagnostics
//! `e712-diag`, both off by default: the lint of each configuration, and
//! the tests with the diagnostics, which the proof's checks read.
//! `[ci.steps]` "e712 node-free" runs all three or none. Without them
//! the features' code and tests would build only where someone asks.

use super::tiers::{TIER_ENV, unit_filter};
use super::{Step, denying_warnings};

/// The packages the feature is declared in, the app's turning on the
/// library's (crates/gui-bench-app/Cargo.toml); a test holds the
/// manifests to it (`steps_node_free_tests.rs`).
const PACKAGES: [&str; 2] = ["vapors-elements", "vapors-gui-bench-app"];

/// The feature, as cargo's `--features` takes it for both packages: the
/// configuration a timed build uses, linted as it is.
const FEATURES: &str = "vapors-elements/e712-node-free,vapors-gui-bench-app/e712-node-free";

/// The feature with its diagnostics (`e712-diag`), which the proof's
/// tests read.
const DIAG_FEATURES: &str = "vapors-elements/e712-diag,vapors-gui-bench-app/e712-diag";

/// Both packages linted with the feature, tests included, as the
/// workspace's clippy step lints them without it.
pub(super) fn node_free_lint() -> Step {
    let mut args = vec!["clippy"];
    args.extend(packages());
    args.extend([
        "--all-targets",
        "--features",
        FEATURES,
        "--",
        "-D",
        "warnings",
    ]);
    Step::new(
        "e712 node-free",
        "cargo",
        &args,
        "a lint only the proof build has: fix it in the code under #[cfg(feature = \"e712-node-free\")], or the code both builds share",
    )
}

/// Both packages linted with the feature's diagnostics (`e712-diag`),
/// tests included: the code only the proof's checks build.
pub(super) fn node_free_diag_lint() -> Step {
    let mut args = vec!["clippy"];
    args.extend(packages());
    args.extend([
        "--all-targets",
        "--features",
        DIAG_FEATURES,
        "--",
        "-D",
        "warnings",
    ]);
    Step::new(
        "e712 node-free diagnostics",
        "cargo",
        &args,
        "a lint only the diagnostics build has: fix it in the code under #[cfg(feature = \"e712-diag\")]",
    )
}

/// Both packages' unit-tier tests with the feature and its diagnostics,
/// warnings denied, as the unit tier runs every package's without them.
pub(super) fn node_free_tests() -> Step {
    let filter = unit_filter();
    let mut args = vec!["nextest", "run"];
    args.extend(packages());
    args.extend(["--features", DIAG_FEATURES, "-E", &filter]);
    let mut step = denying_warnings(Step::new(
        "e712 node-free tests",
        "cargo",
        &args,
        "a test that fails only with node-free instances: the refusal or the answer it names is the proof mode's (crates/elements/src/instance.rs and its modules)",
    ));
    step.env.push((TIER_ENV.to_owned(), "unit".to_owned()));
    step
}

/// `-p <package>` for each package.
fn packages() -> Vec<&'static str> {
    PACKAGES
        .iter()
        .flat_map(|package| ["-p", *package])
        .collect()
}

#[cfg(test)]
#[path = "steps_node_free_tests.rs"]
mod tests;
