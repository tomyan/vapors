//! `[ci.steps]`: what is refused, and where it says so.

use super::tests::{TOUCHE, VAPORS, applies, root_with_every_file};
use crate::config::Config;
use crate::steps::{deny_steps, lint_steps};

/// Line 7 of [`TOUCHE`].
const STARTER_NONE: &str = "\"deny starter\" = \"none: no skill starter\"";

#[test]
fn an_optional_step_with_no_entry_is_refused_naming_it() {
    // Given: touche's settings without the starter's line
    let text = TOUCHE.replace(STARTER_NONE, "");

    // When
    let refusal = applies(&text).expect_err("refused");

    // Then
    assert!(
        refusal.starts_with(
            ".config/factory.toml: [ci.steps] has no entry for \"deny starter\"; fix: "
        ),
        "{refusal}"
    );
}

#[test]
fn no_ci_steps_table_at_all_is_refused_too() {
    let refusal = applies("[web]\npackage = \"p\"\n").expect_err("refused");
    assert!(refusal.contains("no entry for \"nightly\""), "{refusal}");
}

#[test]
fn a_value_that_is_neither_run_nor_none_with_a_reason_is_refused_at_its_line() {
    let values = [
        "yes",
        "none",
        "none:",
        "none:  ",
        "none: <reason>",
        "Run",
        "skip: no need",
    ];
    for value in values {
        // Given
        let text = TOUCHE.replace(STARTER_NONE, &format!("\"deny starter\" = \"{value}\""));

        // When
        let refusal = applies(&text).expect_err(value);

        // Then
        assert!(
            refusal.starts_with(".config/factory.toml:7: [ci.steps] \"deny starter\" = "),
            "{value}: {refusal}"
        );
    }
}

#[test]
fn a_name_that_is_no_optional_step_is_refused_when_the_file_is_read() {
    for name in ["hosts", "host", "fmt", "gpu"] {
        // Given
        let text = format!("{TOUCHE}\"{name}\" = \"run\"\n");
        let config = Config::parse(&text).expect("parses");

        // When
        let refusal = crate::config_schema::check_known(&config)
            .expect_err(name)
            .to_string();

        // Then
        assert!(
            refusal.starts_with(&format!(
                ".config/factory.toml:8: ci.steps.{name} is not a key"
            )),
            "{refusal}"
        );
        assert!(
            refusal.contains("browser profile, deny starter"),
            "{refusal}"
        );
    }
}

#[test]
fn a_step_set_to_run_whose_file_is_absent_is_refused_before_any_step() {
    // Given: vapors' settings in a root without one of the issues check's files
    let root = root_with_every_file("applies-absent");
    std::fs::remove_file(root.join("scripts/fixtures/nightly-scaling.log")).expect("removed");
    let applies = applies(VAPORS).expect("set");

    // When
    let refusal = applies.select(lint_steps(), &root).err().expect("refused");

    // Then: line 3 holds the entry
    assert_eq!(
        refusal,
        ".config/factory.toml:3: [ci.steps] \"nightly issues\" = \"run\", but scripts/fixtures/nightly-scaling.log is absent; fix: restore it, or write `none: <reason>` if this repository has nothing for the step to check"
    );
}

#[test]
fn a_step_set_to_none_whose_files_are_all_here_is_refused_at_its_line() {
    // Given: touche's settings in a root that has everything vapors has
    let root = root_with_every_file("applies-none-present");
    let applies = applies(TOUCHE).expect("set");

    // When: `deny`, which lists none of the nightly steps
    let refusal = applies
        .select(deny_steps(None), &root)
        .err()
        .expect("refused");

    // Then: every entry is checked whichever command runs; line 4 holds the first
    assert!(
        refusal.starts_with(
            ".config/factory.toml:4: [ci.steps] \"nightly\" says none, but every file it checks is here (scripts/nightly-scaling-check.sh, scripts/nightly-scaling.sh); fix: "
        ),
        "{refusal}"
    );
}

#[test]
fn a_step_set_to_none_with_one_of_its_files_absent_is_left_out() {
    // Given: only the nightly check's own script, not what it checks
    let root = crate::scratch::dir("applies-none-partial");
    std::fs::create_dir_all(root.join("scripts")).expect("dir");
    std::fs::write(root.join("scripts/nightly-scaling-check.sh"), "").expect("file");
    let applies = applies(TOUCHE).expect("set");

    // When
    let steps = applies.select(lint_steps(), &root).unwrap_or_default();

    // Then
    assert_eq!(steps.len(), 6);
}
