//! The node-free steps: their command lines, and their feature held to
//! the manifests that declare it.

use super::*;

#[test]
fn the_node_free_step_lints_both_packages_and_their_tests_with_the_feature() {
    // When
    let step = node_free_lint();

    // Then
    assert_eq!(
        step.reproduce(),
        "cargo clippy -p vapors-elements -p vapors-gui-bench-app --all-targets --features vapors-elements/e712-node-free,vapors-gui-bench-app/e712-node-free -- -D warnings"
    );
}

#[test]
fn the_diagnostics_step_lints_both_packages_and_their_tests_with_the_diagnostics_feature() {
    // When
    let step = node_free_diag_lint();

    // Then
    assert_eq!(
        step.reproduce(),
        "cargo clippy -p vapors-elements -p vapors-gui-bench-app --all-targets --features vapors-elements/e712-diag,vapors-gui-bench-app/e712-diag -- -D warnings"
    );
}

#[test]
fn the_node_free_tests_step_runs_both_packages_unit_tests_with_the_diagnostics_feature_denying_warnings()
 {
    // When
    let step = node_free_tests();

    // Then
    assert_eq!(
        step.reproduce(),
        "RUSTFLAGS='-D warnings' VAPORS_TEST_TIER=unit cargo nextest run -p vapors-elements -p vapors-gui-bench-app --features vapors-elements/e712-diag,vapors-gui-bench-app/e712-diag -E 'not (test(/^gpu_/) | test(/::gpu_[^:]*$/)) and not (test(/^pmu_/) | test(/::pmu_[^:]*$/)) and not (test(/^host_/) | test(/::host_[^:]*$/))'"
    );
}

#[test]
fn each_package_declares_the_feature_and_its_diagnostics() {
    // Given: a copy of xtask in a repository without the packages has none to hold
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let config = crate::config::Config::load_from(&root).expect("the settings");
    if config
        .get("ci.steps.e712 node-free")
        .expect("[ci.steps] names the node-free steps")
        != "run"
    {
        return;
    }

    for manifest in [
        "crates/elements/Cargo.toml",
        "crates/gui-bench-app/Cargo.toml",
    ] {
        // When
        let text = std::fs::read_to_string(root.join(manifest)).expect("the manifest");

        // Then
        for feature in ["e712-node-free", "e712-diag"] {
            assert!(
                text.lines()
                    .any(|line| line.starts_with(&format!("{feature} = ["))),
                "{manifest}: no `{feature}` feature: set PACKAGES, FEATURES and DIAG_FEATURES in steps_node_free.rs to the packages that declare it"
            );
        }
    }
}

#[test]
fn the_apps_diagnostics_feature_turns_on_the_librarys() {
    // Given: as above, a copy of xtask in a repository without the packages has none to hold
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let config = crate::config::Config::load_from(&root).expect("the settings");
    if config
        .get("ci.steps.e712 node-free")
        .expect("[ci.steps] names the node-free steps")
        != "run"
    {
        return;
    }
    let text = std::fs::read_to_string(root.join("crates/gui-bench-app/Cargo.toml")).expect(
        "crates/gui-bench-app/Cargo.toml: [ci.steps] runs the node-free steps, which build this package",
    );

    // When
    let line = text.lines().find(|line| line.starts_with("e712-diag = ["));

    // Then: without it the app's proof tests, which read the library's
    // counters, would not build with the app's feature alone
    assert!(
        line.is_some_and(|line| line.contains("\"vapors-elements/e712-diag\"")),
        "crates/gui-bench-app/Cargo.toml: its e712-diag feature must list \"vapors-elements/e712-diag\""
    );
}
