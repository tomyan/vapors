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
fn the_node_free_tests_step_runs_both_packages_unit_tests_with_the_feature_denying_warnings() {
    // When
    let step = node_free_tests();

    // Then
    assert_eq!(
        step.reproduce(),
        "RUSTFLAGS='-D warnings' VAPORS_TEST_TIER=unit cargo nextest run -p vapors-elements -p vapors-gui-bench-app --features vapors-elements/e712-node-free,vapors-gui-bench-app/e712-node-free -E 'not (test(/^gpu_/) | test(/::gpu_[^:]*$/)) and not (test(/^pmu_/) | test(/::pmu_[^:]*$/)) and not (test(/^host_/) | test(/::host_[^:]*$/))'"
    );
}

#[test]
fn each_package_declares_the_feature() {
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
        assert!(
            text.lines()
                .any(|line| line.starts_with("e712-node-free = [")),
            "{manifest}: no `e712-node-free` feature: set PACKAGES and FEATURES in steps_node_free.rs to the packages that declare it"
        );
    }
}
