//! The starter's advisory check: its command line and its offline case.

use super::*;

#[test]
fn the_starters_lock_is_checked_for_advisories_within_a_deadline() {
    // When
    let step = deny_starter_with(None);

    // Then
    assert_eq!(
        step.reproduce(),
        "cargo deny --manifest-path plugins/vapors/skills/vapors/starter/Cargo.toml --config deny.toml check advisories"
    );
    assert!(step.deadline.is_some(), "its fetches need a deadline");
    assert!(step.fix.contains("starter's vapors rev"), "{}", step.fix);
}

#[test]
fn the_starters_manifest_is_a_file_the_workspace_excludes() {
    // Given
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let starter = STARTER_MANIFEST.trim_end_matches("/Cargo.toml");

    // When
    let workspace = std::fs::read_to_string(root.join("Cargo.toml")).expect("the root manifest");

    // Then: cargo refuses a manifest under a workspace that neither lists nor excludes it
    assert!(root.join(STARTER_MANIFEST).is_file(), "{STARTER_MANIFEST}");
    assert!(
        workspace.contains(&format!("exclude = [\"{starter}\"]")),
        "the root Cargo.toml must exclude {starter}"
    );
}

#[test]
fn with_deny_offline_the_step_says_the_starter_is_not_checked_and_runs_no_cargo() {
    for value in ["1", "yes"] {
        // When
        let step = deny_starter_with(Some(std::ffi::OsStr::new(value)));

        // Then
        assert_eq!(step.name, "deny starter (not checked: offline)");
        assert_eq!(step.program, "sh", "{value}");
        assert!(
            step.args.iter().any(|arg| arg.contains("not checked")),
            "{:?}",
            step.args
        );
    }
}
