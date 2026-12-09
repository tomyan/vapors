//! `[files] twin_max_lines`: the twin's limit for the xtask copied from it.

use super::*;

/// touche's shape: its own files at 220, the copied xtask at vapors' 320.
const TWIN: &str =
    "[files]\nmax_lines = \"220\"\ntwin_max_lines = \"320\"\n[gate]\ntwin = \"../vapors\"\n";

fn rule(text: &str) -> Result<Rule, String> {
    Rule::from_config(&Config::parse(text).expect("parses"))
}

#[test]
fn an_xtask_file_is_held_to_the_twins_limit_and_every_other_to_its_own() {
    // Given
    let rule = rule(TWIN).expect("a rule");
    let counted = vec![
        ("xtask/src/main.rs".to_owned(), 320),
        ("xtask/src/steps.rs".to_owned(), 321),
        ("crates/app/src/lib.rs".to_owned(), 221),
        ("crates/xtask/src/lib.rs".to_owned(), 300),
    ];

    // When
    let over: Vec<String> = over_limit(&counted, &rule)
        .into_iter()
        .map(|finding| finding.path)
        .collect();

    // Then
    assert_eq!(
        over,
        [
            "xtask/src/steps.rs",
            "crates/app/src/lib.rs",
            "crates/xtask/src/lib.rs"
        ]
    );
}

#[test]
fn the_message_names_the_limit_the_file_was_held_to() {
    // Given
    let rule = rule(TWIN).expect("a rule");
    let counted = vec![
        ("xtask/src/steps.rs".to_owned(), 321),
        ("crates/app/src/lib.rs".to_owned(), 221),
    ];

    // When
    let message = report(&over_limit(&counted, &rule), &rule).expect_err("over");

    // Then
    assert!(
        message.contains("xtask/src/steps.rs: 321 lines, over 320;"),
        "{message}"
    );
    assert!(
        message.contains("crates/app/src/lib.rs: 221 lines, over 220;"),
        "{message}"
    );
}

#[test]
fn without_the_setting_an_xtask_file_is_held_to_max_lines() {
    // Given
    let rule = rule("[files]\nmax_lines = \"220\"\n").expect("a rule");
    let counted = vec![("xtask/src/main.rs".to_owned(), 221)];

    // When / Then
    assert_eq!(over_limit(&counted, &rule).len(), 1);
}

#[test]
fn an_allowance_for_an_xtask_file_within_the_twins_limit_is_stale() {
    // Given
    let text = format!("{TWIN}[files.allow]\n\"xtask/src/main.rs\" = \"why\"\n");
    let rule = rule(&text).expect("a rule");
    let counted = vec![("xtask/src/main.rs".to_owned(), 300)];

    // When
    let refusal = check_allowances(&counted, &rule).expect_err("stale");

    // Then
    assert!(refusal.contains("is 300 lines, within 320"), "{refusal}");
}

#[test]
fn the_setting_without_a_twin_is_refused_at_its_line() {
    // When
    let refusal =
        rule("[files]\nmax_lines = \"220\"\ntwin_max_lines = \"320\"\n").expect_err("refused");

    // Then
    assert!(
        refusal.starts_with(
            ".config/factory.toml:3: [files] twin_max_lines is set, but [gate] twin is not"
        ),
        "{refusal}"
    );
}

#[test]
fn a_setting_that_is_not_a_number_is_refused_at_its_line() {
    // When
    let refusal = rule(&TWIN.replace("\"320\"", "\"vapors'\"")).expect_err("refused");

    // Then
    assert_eq!(
        refusal,
        ".config/factory.toml:3: [files] twin_max_lines = \"vapors'\" is not a number"
    );
}
