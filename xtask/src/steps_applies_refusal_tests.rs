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
                ".config/factory.toml:10: ci.steps.{name} is not a key"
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
fn a_step_set_to_none_whose_files_are_here_is_refused_at_its_line() {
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
            ".config/factory.toml:4: [ci.steps] \"nightly\" says none, but scripts/nightly-scaling-check.sh is here; fix: "
        ),
        "{refusal}"
    );
}

#[test]
fn a_step_set_to_none_with_any_one_of_its_files_here_is_refused_naming_the_file() {
    // The check's own file deleted and what it checks left, or the other
    // way about: either leaves something a `none` would stop checking.
    let files = [
        (5, "scripts/nightly-scaling-issues.sh"),
        (5, "scripts/fixtures/nightly-scaling.log"),
        (6, "scripts/browser.sh"),
        (7, "plugins/vapors/skills/vapors/starter/Cargo.toml"),
        (7, ".config/deny-starter.toml"),
    ];
    for (line, file) in files {
        // Given: a root holding that file alone
        let root = crate::scratch::dir("applies-none-one-file");
        std::fs::create_dir_all(root.join(file).parent().expect("a parent")).expect("dir");
        std::fs::write(root.join(file), "").expect("file");

        // When
        let refusal = applies(TOUCHE)
            .expect("set")
            .select(lint_steps(), &root)
            .err()
            .expect(file);

        // Then
        assert!(
            refusal.starts_with(&format!(".config/factory.toml:{line}: [ci.steps] ")),
            "{refusal}"
        );
        assert!(
            refusal.contains(&format!("says none, but {file} is here; fix: ")),
            "{refusal}"
        );
    }
}

#[test]
fn an_optional_step_that_was_never_read_is_refused_not_passed_over() {
    // Given: what `from_config` never builds, an entry short
    let mut applies = applies(VAPORS).expect("set");
    applies.said.remove("deny starter");
    let root = root_with_every_file("applies-not-read");

    // When
    let refusal = applies.select(lint_steps(), &root).err().expect("refused");

    // Then
    assert!(
        refusal
            .starts_with(".config/factory.toml: [ci.steps] \"deny starter\" was not read; fix: "),
        "{refusal}"
    );
}
