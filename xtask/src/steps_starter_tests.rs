//! The starter's advisory check: its command line and its offline case.

use super::*;

#[test]
fn the_starters_lock_is_checked_for_advisories_within_a_deadline() {
    // When
    let step = deny_starter_with(None);

    // Then
    assert_eq!(
        step.reproduce(),
        "cargo deny --locked --manifest-path plugins/vapors/skills/vapors/starter/Cargo.toml --config .config/deny-starter.toml check advisories"
    );
    assert!(step.deadline.is_some(), "its fetches need a deadline");
    assert!(step.fix.contains("starter's vapors rev"), "{}", step.fix);
    assert!(step.fix.contains(STARTER_DENY), "{}", step.fix);
}

#[test]
fn the_starters_deny_config_is_a_file_with_the_two_step_procedure() {
    // When
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let config = std::fs::read_to_string(root.join(STARTER_DENY)).expect(STARTER_DENY);

    // Then
    assert!(config.contains("starter pin follows"), "{config}");
    assert!(config.contains("[advisories]"), "{config}");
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
    // When
    let step = deny_starter_with(Some(std::ffi::OsStr::new("1")));

    // Then: it passes, and its name in the report says what it did not do
    assert_eq!(step.name, "deny starter (not checked: offline)");
    assert_eq!(step.program, "sh");
    assert!(!step.args.iter().any(|arg| arg.contains("exit 1")));
    assert!(step.args.iter().any(|arg| arg.contains("not checked")));
}

#[test]
fn a_value_of_the_variable_the_deny_step_does_not_know_is_refused_here_too() {
    // Given: a word, the empty value, and bytes that are not UTF-8
    let not_unicode = std::os::unix::ffi::OsStrExt::from_bytes(b"1\xff");
    for value in [
        std::ffi::OsStr::new("0"),
        std::ffi::OsStr::new(""),
        not_unicode,
    ] {
        // When
        let step = deny_starter_with(Some(value));

        // Then: a step that fails, naming the value
        assert_eq!(step.name, "deny starter", "{value:?}");
        assert!(
            step.args.iter().any(|arg| arg.contains("exit 1")),
            "{value:?}"
        );
        assert!(step.fix.contains(&format!("{value:?}")), "{}", step.fix);
    }
}
