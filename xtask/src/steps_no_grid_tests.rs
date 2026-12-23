//! The no-grid steps: their command lines, and their feature list held
//! to vapors-elements' manifest.

use super::*;

const MANIFEST: &str = "crates/elements/Cargo.toml";

#[test]
fn the_no_grid_step_lints_the_elements_library_with_the_default_features_but_grid() {
    // When
    let step = elements_no_grid();

    // Then
    assert_eq!(
        step.reproduce(),
        "cargo clippy -p vapors-elements --lib --no-default-features --features complex-script-breaks,geist -- -D warnings"
    );
}

#[test]
fn the_no_grid_tests_step_runs_the_elements_unit_tests_without_grid_denying_warnings() {
    // When
    let step = elements_no_grid_tests();

    // Then
    assert_eq!(
        step.reproduce(),
        "RUSTFLAGS='-D warnings' VAPORS_TEST_TIER=unit cargo nextest run -p vapors-elements --no-default-features --features complex-script-breaks,geist -E 'not (test(/^gpu_/) | test(/::gpu_[^:]*$/)) and not (test(/^pmu_/) | test(/::pmu_[^:]*$/)) and not (test(/^host_/) | test(/::host_[^:]*$/))'"
    );
}

#[test]
fn the_grid_off_step_runs_grid_off_alone_and_fails_when_it_holds_no_test() {
    // When
    let step = elements_grid_off_ran();

    // Then
    assert_eq!(
        step.reproduce(),
        "RUSTFLAGS='-D warnings' VAPORS_TEST_TIER=unit cargo nextest run -p vapors-elements --no-default-features --features complex-script-breaks,geist -E 'test(/^grid_off::/)' --no-tests fail"
    );
}

#[test]
fn the_no_grid_features_are_the_elements_default_features_but_grid() {
    // Given: a copy of xtask in a repository without the crate has no list to hold
    let Some(root) = root_with_elements() else {
        return;
    };
    let manifest = std::fs::read_to_string(root.join(MANIFEST)).expect("the elements manifest");

    // When
    let default = default_features(&manifest);

    // Then
    let without_grid: Vec<&str> = default.iter().copied().filter(|f| *f != "grid").collect();
    assert!(
        default.contains(&"grid"),
        "{MANIFEST}: default has no grid: {default:?}"
    );
    assert_eq!(
        NO_GRID_FEATURES,
        without_grid.join(","),
        "{MANIFEST}'s default features changed: set NO_GRID_FEATURES in steps_no_grid.rs to them without grid"
    );
}

/// This repository's root where its `[ci.steps]` runs the no-grid steps.
/// Where it says none (a copy of xtask in a repository without
/// vapors-elements, touché), `None`, once the manifest is seen to be
/// absent.
fn root_with_elements() -> Option<std::path::PathBuf> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let config = crate::config::Config::load_from(&root).expect("the settings");
    let said = config.get("ci.steps.elements without grid");
    if said.expect("[ci.steps] names the no-grid steps") == "run" {
        return Some(root);
    }
    let here = root.join(MANIFEST).is_file();
    assert!(
        !here,
        "[ci.steps] says none of the no-grid steps, but {MANIFEST} is here"
    );
    None
}

/// The names in the manifest's one-line `default = [...]`, refusing any
/// other shape at its line.
fn default_features(manifest: &str) -> Vec<&str> {
    let (number, line) = manifest
        .lines()
        .enumerate()
        .find(|(_, line)| line.starts_with("default ="))
        .unwrap_or_else(|| panic!("{MANIFEST}: no `default` feature line"));
    let list = line
        .strip_prefix("default = [")
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or_else(|| {
            panic!(
                "{MANIFEST}:{}: `{line}` is not `default = [\"a\", ...]` on one line",
                number + 1
            )
        });
    list.split(',')
        .map(|name| name.trim().trim_matches('"'))
        .collect()
}
