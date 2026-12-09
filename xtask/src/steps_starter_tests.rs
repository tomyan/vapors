//! The starter's advisory check: its command line and its offline case.

use super::*;

/// This repository's root where its `[ci.steps]` says the starter's
/// check runs, for the tests of the starter's own files. Where it says
/// none (a copy of xtask in a repository with no starter), `None`, once
/// neither file is seen to be there.
fn root_with_a_starter() -> Option<std::path::PathBuf> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let config = crate::config::Config::load_from(&root).expect("the settings");
    let said = config.get("ci.steps.deny starter");
    if said.expect("[ci.steps] names the starter's check") == "run" {
        return Some(root);
    }
    for file in [STARTER_MANIFEST, STARTER_DENY] {
        let here = root.join(file).is_file();
        assert!(
            !here,
            "[ci.steps] says none of the starter, but {file} is here"
        );
    }
    None
}

#[test]
fn the_starters_lock_is_checked_for_advisories_within_a_deadline() {
    // When
    let step = deny_starter_with(None);

    // Then
    assert_eq!(
        step.reproduce(),
        "cargo deny --locked --manifest-path plugins/vapors/skills/vapors/starter/Cargo.toml --config .config/deny-starter.toml check -D advisory-not-detected -D yanked-not-detected advisories"
    );
    assert!(step.deadline.is_some(), "its fetches need a deadline");
    assert!(step.fix.contains("starter's vapors rev"), "{}", step.fix);
    assert!(step.fix.contains(STARTER_DENY), "{}", step.fix);
}

#[test]
fn the_starters_deny_config_is_a_file_with_the_two_step_procedure() {
    // Given
    let Some(root) = root_with_a_starter() else {
        return;
    };

    // When
    let config = std::fs::read_to_string(root.join(STARTER_DENY)).expect(STARTER_DENY);

    // Then
    assert!(config.contains("starter pin follows"), "{config}");
    assert!(config.contains("[advisories]"), "{config}");
}

#[test]
fn the_starters_manifest_is_a_file_the_workspace_excludes() {
    // Given
    let Some(root) = root_with_a_starter() else {
        return;
    };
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
fn the_starters_config_refuses_yanked_versions_and_every_ignore_says_what_waits() {
    // When: the file as committed. Its ignore list is empty except while
    // a pin move is open (the procedure's step 1).
    let Some(root) = root_with_a_starter() else {
        return;
    };
    let config = std::fs::read_to_string(root.join(STARTER_DENY)).expect(STARTER_DENY);
    let settings: Vec<&str> = config
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();

    // Then
    assert!(settings.contains(&"yanked = \"deny\""), "{settings:?}");
    for entry in ignore_entries(&settings) {
        assert!(
            names_an_advisory_or_one_version(entry)
                && entry.matches('{').count() == 1
                && entry.contains(", reason = \"starter pin follows: ")
                && entry.ends_with("\" },"),
            "an ignore is one line naming its advisory, or one yanked crate at one version, and what waits: {entry}"
        );
    }
}

/// `{ id = "RUSTSEC-…"`, or `{ crate = "<name>@<x.y.z>"`: a yanked
/// version is ignored by its crate spec at one exact version, never by a
/// bare name, a partial version or a requirement.
fn names_an_advisory_or_one_version(entry: &str) -> bool {
    if entry.starts_with("{ id = \"RUSTSEC-") {
        return true;
    }
    let Some(spec) = entry.strip_prefix("{ crate = \"") else {
        return false;
    };
    let spec = spec.split('"').next().unwrap_or_default();
    let Some((name, version)) = spec.split_once('@') else {
        return false;
    };
    !name.is_empty() && is_exact_version(version)
}

/// Three dot-separated numbers, as `1.0.229`.
fn is_exact_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

#[test]
fn an_ignore_names_an_advisory_or_one_crate_at_one_version() {
    // Given
    let accepted = [
        "{ id = \"RUSTSEC-2026-0001\", reason = \"starter pin follows: #1\" },",
        "{ crate = \"serde@1.0.229\", reason = \"starter pin follows: #1\" },",
    ];
    let refused = [
        "{ crate = \"serde\", reason = \"starter pin follows: #1\" },",
        "{ crate = \"@1.0.229\", reason = \"starter pin follows: #1\" },",
        "{ crate = \"serde@\", reason = \"starter pin follows: #1\" },",
        "{ crate = \"serde@1\", reason = \"starter pin follows: #1\" },",
        "{ crate = \"serde@*\", reason = \"starter pin follows: #1\" },",
        "{ crate = \"serde@1.0.x\", reason = \"starter pin follows: #1\" },",
        "{ crate = \"serde@>=1.0.229\", reason = \"starter pin follows: #1\" },",
        "{ name = \"serde@1.0.229\", reason = \"starter pin follows: #1\" },",
    ];

    // When
    let verdict = |entry: &&str| names_an_advisory_or_one_version(entry);
    let wrongly_refused: Vec<&str> = accepted
        .iter()
        .filter(|entry| !verdict(entry))
        .copied()
        .collect();
    let wrongly_accepted: Vec<&str> = refused
        .iter()
        .filter(|entry| verdict(entry))
        .copied()
        .collect();

    // Then
    assert!(wrongly_refused.is_empty(), "{wrongly_refused:?}");
    assert!(wrongly_accepted.is_empty(), "{wrongly_accepted:?}");
}

/// The lines between `ignore = [` and its `]`: none for `ignore = []`.
/// Any other spelling of the list's opening line is refused.
fn ignore_entries<'a>(settings: &[&'a str]) -> Vec<&'a str> {
    if settings.contains(&"ignore = []") {
        return Vec::new();
    }
    let open = settings.iter().position(|line| *line == "ignore = [");
    let open = open.expect("`ignore = []`, or `ignore = [` with one entry to a line");
    let rest = &settings[open + 1..];
    let close = rest
        .iter()
        .position(|line| *line == "]")
        .expect("the list's `]`");
    rest[..close].to_vec()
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
        assert!(
            step.args
                .iter()
                .any(|arg| arg.contains(&format!("{value:?}")))
        );
        assert!(
            step.fix.contains("to check the starter's lock"),
            "{}",
            step.fix
        );
    }
}
