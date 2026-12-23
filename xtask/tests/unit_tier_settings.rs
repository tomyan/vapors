//! The unit tier reads `[ci.steps]` from the workspace root at or above
//! where it runs (`steps.rs` `unit_tests`); with no settings file there
//! or above, it refuses, naming the directory it searched from. A run
//! from a subdirectory is pinned by `target_cap_wiring`.

#[allow(
    dead_code,
    reason = "each test binary compiles `support` and uses part of it"
)]
mod support;

use std::time::Duration;

#[test]
fn the_unit_tier_outside_any_workspace_refuses_naming_where_it_searched() {
    // Given: a directory with no settings file in it or above it
    let scratch = tempfile::Builder::new()
        .prefix("xtask-no-settings-")
        .tempdir()
        .expect("scratch");
    let (dir, tmp) = (scratch.path(), scratch.path().join("tmp"));
    std::fs::create_dir(&tmp).expect("tmp");
    let bin = support::bin(dir, support::NO_WORK);
    let mut child = support::xtask(dir, &bin, &tmp);
    std::fs::remove_dir_all(dir.join(".config")).expect("no settings");
    let above = dir
        .ancestors()
        .find(|at| at.join(".config/factory.toml").is_file());
    assert_eq!(
        above, None,
        "this test needs no settings file above the temp dir"
    );

    // When
    child.args(["test", "--tier", "unit"]);
    // the deadline support_tests gives a child that runs no build
    let output = support::output_within(child, Duration::from_secs(5));

    // Then
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(!output.status.success(), "{text}");
    // `FAIL test:` is main.rs refusing the command before any step; the
    // build directory's cap, which searches the same way, would refuse
    // inside the `unit` step instead (`FAIL unit`)
    let searched = format!("FAIL test: no .config/factory.toml in {}", dir.display());
    assert!(text.contains(&searched), "{text}");
    assert!(!text.contains("stand-in cargo"), "it ran a step: {text}");
}
