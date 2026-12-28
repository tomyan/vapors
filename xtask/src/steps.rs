//! The steps the factory knows how to run, and which commands use them.
//!
//! Order matters: `ci()` runs the fastest checks first so most failures
//! show within the first minute.

pub use crate::step::Step;
use crate::steps_checks::{
    browser_profile, builds, files, imports, layers, nightly, nightly_issues,
};

#[path = "steps_tiers.rs"]
mod tiers;
use tiers::{gpu, host, pmu, sdk_host, unit};

#[path = "steps_starter.rs"]
mod starter;
use starter::deny_starter_with;

#[path = "steps_deny.rs"]
mod deny;
pub use deny::{DENY_OFFLINE, refuse_deny_offline};
use deny::{deny_with, refused_deny};

#[path = "steps_no_grid.rs"]
mod no_grid;
use no_grid::{elements_grid_off_ran, elements_no_grid, elements_no_grid_tests};
#[path = "steps_node_free.rs"]
mod node_free;
use node_free::{node_free_diag_lint, node_free_lint, node_free_tests};

#[path = "steps_applies.rs"]
mod applies;
pub use applies::OPTIONAL;
use applies::{
    Applies, BROWSER_PROFILE, DENY_STARTER, E712_NODE_FREE, ELEMENTS_NO_GRID, Listed, NIGHTLY,
    NIGHTLY_ISSUES, optional,
};

fn tools() -> Step {
    Step::new(
        "tools",
        "cargo",
        &["xtask", "check-tools"],
        "run `cargo xtask setup`",
    )
}

fn fmt() -> Step {
    Step::new(
        "fmt",
        "cargo",
        &["fmt", "--all", "--check"],
        "run `cargo fmt --all`",
    )
}

fn clippy() -> Step {
    Step::new(
        "clippy",
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        "fix the lint, or allow it at the site with a comment saying why",
    )
}

/// The web package and everything under it, linted for the browser
/// target, so a native-only `use` in a shared crate fails here and not
/// in the trunk build.
fn wasm(web_package: &str) -> Step {
    denying_warnings(Step::new(
        "wasm",
        "cargo",
        &[
            "clippy",
            "--target",
            "wasm32-unknown-unknown",
            "-p",
            web_package,
            "--",
            "-D",
            "warnings",
        ],
        "put the native-only code under cfg(not(target_family = \"wasm\")) and give the web its own",
    ))
}

/// `step` with `RUSTFLAGS=-D warnings`, as CI sets it: clippy's own
/// `-- -D warnings` covers only the package named, and a warning in a
/// dependency (runtime, engine, document, viewer) would pass.
fn denying_warnings(mut step: Step) -> Step {
    step.env
        .push(("RUSTFLAGS".to_owned(), "-D warnings".to_owned()));
    step
}

/// The web package linted as trunk builds it, in release: code under
/// `cfg(debug_assertions)` is gone there, so a binding only debug code
/// reads is unused (#34's `stub_scenario`, which passed `wasm` and failed
/// the page build).
fn wasm_release(web_package: &str) -> Step {
    denying_warnings(Step::new(
        "wasm release",
        "cargo",
        &[
            "clippy",
            "--target",
            "wasm32-unknown-unknown",
            "-p",
            web_package,
            "--release",
            "--",
            "-D",
            "warnings",
        ],
        "a binding or import only debug builds use: cfg it out in release, or use it there",
    ))
}

/// `steps` without those named in `except`, each skip printed: for a
/// caller that cannot run them and declares why at its call
/// (`api_push.rs`).
///
/// # Errors
///
/// A name no step has, naming the steps there are.
pub fn without(steps: Vec<Step>, except: &[String]) -> Result<Vec<Step>, String> {
    if let Some(unknown) = except
        .iter()
        .find(|name| steps.iter().all(|step| &step.name != *name))
    {
        let names: Vec<&str> = steps.iter().map(|step| step.name.as_str()).collect();
        return Err(format!(
            "--except {unknown}: ci has no such step ({})",
            names.join(", ")
        ));
    }
    for name in except {
        println!("skip {name}: --except, declared by the caller");
    }
    Ok(steps
        .into_iter()
        .filter(|step| !except.contains(&step.name))
        .collect())
}

/// The steps of `listed` that `[ci.steps]` says run in this repository,
/// whose root is the current directory.
fn here(listed: Vec<Listed>) -> Result<Vec<Step>, String> {
    Applies::load()?.select(listed, std::path::Path::new("."))
}

/// Everything CI runs here, fastest first. `web_package` is
/// `web.package` from `.config/factory.toml`.
///
/// # Errors
///
/// `[ci.steps]`'s refusal (`steps_applies.rs`).
pub fn ci(web_package: &str) -> Result<Vec<Step>, String> {
    here(ci_with(
        web_package,
        std::env::var_os(DENY_OFFLINE).as_deref(),
    ))
}

/// [`ci`]'s steps in every repository, for [`DENY_OFFLINE`]'s value,
/// which names one of them.
///
/// The unit tier's steps are [`unit_steps`]'s, so ci and
/// `cargo xtask test --tier unit` (the hosted ci job's unit step, the
/// pre-push hook) run one list.
fn ci_with(web_package: &str, offline: Option<&std::ffi::OsStr>) -> Vec<Listed> {
    let mut steps = vec![
        tools().into(),
        fmt().into(),
        files().into(),
        layers().into(),
        builds().into(),
        imports().into(),
        optional(NIGHTLY, nightly()),
        optional(NIGHTLY_ISSUES, nightly_issues()),
        optional(BROWSER_PROFILE, browser_profile()),
        deny_with(offline).into(),
        optional(DENY_STARTER, deny_starter_with(offline)),
        clippy().into(),
        optional(ELEMENTS_NO_GRID, elements_no_grid()),
        optional(E712_NODE_FREE, node_free_lint()),
        optional(E712_NODE_FREE, node_free_diag_lint()),
        wasm(web_package).into(),
        wasm_release(web_package).into(),
    ];
    steps.extend(unit_steps());
    steps.extend([host().into(), gpu().into()]);
    steps
}

/// The wasm lints alone, debug and release.
pub fn wasm_lint(web_package: &str) -> Vec<Step> {
    vec![wasm(web_package), wasm_release(web_package)]
}

/// cargo-deny alone: the workspace's lock, then the starter's where
/// `[ci.steps]` says so. Hosted CI and the gate reach the starter's
/// check through this command.
///
/// # Errors
///
/// `[ci.steps]`'s refusal (`steps_applies.rs`).
pub fn deny_check() -> Result<Vec<Step>, String> {
    here(deny_steps(std::env::var_os(DENY_OFFLINE).as_deref()))
}

fn deny_steps(offline: Option<&std::ffi::OsStr>) -> Vec<Listed> {
    vec![
        deny_with(offline).into(),
        optional(DENY_STARTER, deny_starter_with(offline)),
    ]
}

/// Formatting and lints only.
///
/// # Errors
///
/// `[ci.steps]`'s refusal (`steps_applies.rs`).
pub fn lint() -> Result<Vec<Step>, String> {
    here(lint_steps())
}

fn lint_steps() -> Vec<Listed> {
    vec![
        fmt().into(),
        files().into(),
        layers().into(),
        builds().into(),
        imports().into(),
        optional(NIGHTLY, nightly()),
        optional(NIGHTLY_ISSUES, nightly_issues()),
        optional(BROWSER_PROFILE, browser_profile()),
        clippy().into(),
        optional(ELEMENTS_NO_GRID, elements_no_grid()),
        optional(E712_NODE_FREE, node_free_lint()),
        optional(E712_NODE_FREE, node_free_diag_lint()),
    ]
}

/// The unit tier: every package's unit tests, then vapors-elements'
/// without grid where `[ci.steps]` says so. Its settings are the
/// workspace's at or above the current directory, so the tier runs from
/// any directory inside it, as it did before it had settings to read.
///
/// # Errors
///
/// No settings file there or above, naming the directory searched; or
/// `[ci.steps]`'s refusal (`steps_applies.rs`).
pub fn unit_tests() -> Result<Vec<Step>, String> {
    at_workspace_root(unit_steps())
}

/// The steps of `listed` that `[ci.steps]` says run, read from the
/// nearest workspace root at or above the current directory.
fn at_workspace_root(listed: Vec<Listed>) -> Result<Vec<Step>, String> {
    let here = std::env::current_dir().map_err(|e| format!("the current directory: {e}"))?;
    let root = crate::target_cap::workspace_root(&here)?;
    let config = crate::config::Config::load_from(&root).map_err(|e| e.to_string())?;
    Applies::from_config(&config)?.select(listed, &root)
}

fn unit_steps() -> Vec<Listed> {
    vec![
        unit().into(),
        optional(ELEMENTS_NO_GRID, elements_no_grid_tests()),
        optional(ELEMENTS_NO_GRID, elements_grid_off_ran()),
        optional(E712_NODE_FREE, node_free_tests()),
    ]
}

/// The GPU tier.
pub fn gpu_tests() -> Vec<Step> {
    vec![gpu()]
}

/// The host tier: what only the host has (`steps_tiers.rs` `HOST_TESTS`).
pub fn host_tests() -> Vec<Step> {
    vec![host()]
}

/// The SDK harness's host tests: never part of `ci`
/// (`steps_tiers.rs` `SDK_HARNESS_TESTS`).
pub fn sdk_host_tests() -> Vec<Step> {
    vec![sdk_host()]
}

/// The hardware-counter tier: never part of `ci`.
pub fn pmu_tests() -> Vec<Step> {
    vec![pmu()]
}

#[cfg(test)]
#[path = "steps_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "steps_nextest_tests.rs"]
mod nextest_tests;
