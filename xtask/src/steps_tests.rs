//! The factory's steps: their order and their command lines.

use super::*;

/// `ci`'s steps in every repository, optional ones included.
fn all_ci() -> Vec<Step> {
    let listed = ci_with("web", None);
    listed.into_iter().map(|listed| listed.step).collect()
}

#[test]
fn ci_runs_fastest_checks_first() {
    // Given
    let steps = ci_with("vapors-web-demo", None);

    // When
    let names: Vec<&str> = steps.iter().map(|s| s.step.name.as_str()).collect();

    // Then
    assert_eq!(
        names,
        [
            "tools",
            "fmt",
            "files",
            "layers",
            "builds",
            "imports",
            "nightly",
            "nightly issues",
            "browser profile",
            "deny",
            "deny starter",
            "clippy",
            "elements without grid",
            "e712 node-free",
            "e712 node-free diagnostics",
            "wasm",
            "wasm release",
            "unit",
            "elements without grid tests",
            "elements without grid: grid_off",
            "e712 node-free tests",
            "host",
            "gpu"
        ]
    );
}

#[test]
fn reproduce_line_is_the_pasteable_command() {
    // Given
    let step = fmt();

    // When
    let line = step.reproduce();

    // Then
    assert_eq!(line, "cargo fmt --all --check");
}

#[test]
fn wasm_step_lints_the_configured_package_for_the_browser_target() {
    // Given
    let step = wasm("vapors-web-demo");

    // When
    let line = step.reproduce();

    // Then
    assert_eq!(
        line,
        "RUSTFLAGS='-D warnings' cargo clippy --target wasm32-unknown-unknown -p vapors-web-demo -- -D warnings"
    );
}

#[test]
fn the_wasm_release_step_lints_the_package_as_trunk_builds_it() {
    // Given: trunk builds the page in release, where debug-only code is gone
    let step = wasm_release("touche-web");

    // When
    let line = step.reproduce();

    // Then
    assert_eq!(
        line,
        "RUSTFLAGS='-D warnings' cargo clippy --target wasm32-unknown-unknown -p touche-web --release -- -D warnings"
    );
    assert_eq!(
        wasm_lint("touche-web").len(),
        2,
        "`cargo xtask wasm` runs both"
    );
}

#[test]
fn the_deny_step_checks_every_section_within_its_deadline() {
    // When
    let step = super::deny_with(None);

    // Then
    assert_eq!(step.reproduce(), "cargo deny check");
    assert!(
        step.deadline.is_some(),
        "the advisory fetch needs a deadline"
    );
    assert!(step.fix.contains("offline"), "{}", step.fix);
}

#[test]
fn lint_checks_layers_builds_and_imports_after_files_and_before_clippy() {
    // When
    let names: Vec<String> = lint_steps().into_iter().map(|s| s.step.name).collect();

    // Then
    assert_eq!(
        names,
        [
            "fmt",
            "files",
            "layers",
            "builds",
            "imports",
            "nightly",
            "nightly issues",
            "browser profile",
            "clippy",
            "elements without grid",
            "e712 node-free",
            "e712 node-free diagnostics"
        ]
    );
}

#[test]
fn ci_without_a_named_step_runs_every_other() {
    // Given
    let all = all_ci();

    // When
    let names: Vec<String> = super::without(all, &["gpu".to_owned()])
        .expect("known")
        .into_iter()
        .map(|step| step.name)
        .collect();

    // Then
    assert!(!names.contains(&"gpu".to_owned()), "{names:?}");
    assert_eq!(names.len(), all_ci().len() - 1);
}

#[test]
fn ci_without_a_step_it_does_not_have_is_refused_naming_its_steps() {
    let refused = super::without(all_ci(), &["gpus".to_owned()])
        .err()
        .expect("refused");
    assert!(
        refused.starts_with("--except gpus: ci has no such step (tools, fmt"),
        "{refused}"
    );
}

#[test]
fn the_deny_step_runs_every_check_offline_when_the_sandbox_says_so() {
    // When
    let step = super::deny_with(Some(std::ffi::OsStr::new("1")));

    // Then
    assert_eq!(step.reproduce(), "cargo deny --offline check");
}

#[test]
fn the_deny_step_refuses_a_value_of_its_variable_it_does_not_know() {
    // Given: a word, and bytes that are not UTF-8
    let not_unicode = std::os::unix::ffi::OsStrExt::from_bytes(b"1\xff");
    for value in [std::ffi::OsStr::new("yes"), not_unicode] {
        // When
        let step = super::deny_with(Some(value));

        // Then: a step that fails, naming the value
        assert_eq!(step.program, "sh", "{value:?}");
        assert!(
            step.fix.contains(&format!("VAPORS_DENY_OFFLINE={value:?}")),
            "{}",
            step.fix
        );
    }
}

#[test]
fn the_gate_refuses_to_run_while_deny_is_switched_offline() {
    assert_eq!(super::refuse_deny_offline(None), Ok(()));
    let refused = super::refuse_deny_offline(Some(std::ffi::OsStr::new("1"))).expect_err("refused");
    assert!(
        refused.starts_with("VAPORS_DENY_OFFLINE=\"1\" is set"),
        "{refused}"
    );
}

#[test]
fn ci_in_the_sandbox_names_the_starter_check_it_does_not_run() {
    // When: the API builder's sandbox, where the variable is 1
    let steps = ci_with("vapors-web-demo", Some(std::ffi::OsStr::new("1")));

    // Then
    let names: Vec<&str> = steps.iter().map(|s| s.step.name.as_str()).collect();
    assert_eq!(
        names[9..11],
        ["deny", "deny starter (not checked: offline)"]
    );
}

#[test]
fn cargo_xtask_deny_checks_the_workspaces_lock_and_then_the_starters() {
    // When
    let steps = super::deny_steps(None);

    // Then
    let lines: Vec<String> = steps.iter().map(|s| s.step.reproduce()).collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], "cargo deny check");
    assert!(lines[1].contains("starter/Cargo.toml"), "{}", lines[1]);
}
