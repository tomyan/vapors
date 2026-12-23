//! The steps that build vapors-elements without its `grid` feature, as
//! a user who leaves it out builds it: `[ci.steps]` "elements without
//! grid" runs all three or none.

use super::tiers::{TIER_ENV, unit_filter};
use super::{Step, denying_warnings};

/// vapors-elements' default features without `grid`, as cargo's
/// `--features` takes them: `default` in crates/elements/Cargo.toml,
/// which a test holds this to (`steps_no_grid_tests.rs`).
const NO_GRID_FEATURES: &str = "complex-script-breaks,geist";

/// vapors-elements' library linted with its default features but `grid`:
/// a user who leaves the feature out must still get a library that
/// builds, with no warning that build alone has.
pub(super) fn elements_no_grid() -> Step {
    Step::new(
        "elements without grid",
        "cargo",
        &[
            "clippy",
            "-p",
            "vapors-elements",
            "--lib",
            "--no-default-features",
            "--features",
            NO_GRID_FEATURES,
            "--",
            "-D",
            "warnings",
        ],
        "a use of grid (taffy's Display::Grid, the grid styles) outside #[cfg(feature = \"grid\")]: gate it, as crates/elements/src/style/grid_gate.rs does",
    )
}

/// vapors-elements' tests run with its default features but `grid`, in
/// the unit tier: its tests (the tier's filter and variable), and
/// warnings denied, as hosted CI builds them. `tests/grid_off.rs` runs
/// only here, and a test whose page uses grid is gated on the feature.
pub(super) fn elements_no_grid_tests() -> Step {
    no_grid_nextest(
        "elements without grid tests",
        &unit_filter(),
        &[],
        "a test that fails only without grid: gate it on #[cfg(feature = \"grid\")] if its page uses grid, or fix the no-grid path it found; a warning only that build has: gate what only grid code uses",
    )
}

/// `tests/grid_off.rs` run alone from the same build, failing when it
/// holds no test: so a test build that has `grid` after all (a
/// dev-dependency turning it on), where that file is compiled out and
/// the gated tests run, fails here rather than passing unchecked.
pub(super) fn elements_grid_off_ran() -> Step {
    no_grid_nextest(
        "elements without grid: grid_off",
        "test(/^grid_off::/)",
        &["--no-tests", "fail"],
        "the no-grid test build has grid on, so tests/grid_off.rs is compiled out: find what turns vapors-elements' grid on in a test build (`cargo tree -e features -i vapors-elements`, with the dev-dependencies) and stop it",
    )
}

/// nextest on vapors-elements without grid, as the unit tier runs it:
/// the tests `filter` selects, `extra` after.
fn no_grid_nextest(name: &str, filter: &str, extra: &[&str], fix: &str) -> Step {
    let mut args = vec![
        "nextest",
        "run",
        "-p",
        "vapors-elements",
        "--no-default-features",
        "--features",
        NO_GRID_FEATURES,
        "-E",
        filter,
    ];
    args.extend_from_slice(extra);
    let mut step = denying_warnings(Step::new(name, "cargo", &args, fix));
    step.env.push((TIER_ENV.to_owned(), "unit".to_owned()));
    step
}

#[cfg(test)]
#[path = "steps_no_grid_tests.rs"]
mod tests;
