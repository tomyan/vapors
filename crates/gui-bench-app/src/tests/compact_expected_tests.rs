//! The expected-counts reader: the committed fixture, a count line, and
//! each way a fixture or a count line is refused or fails. Whole runs:
//! `compact_expected_run_tests.rs`.
use std::path::Path;

use super::{Answer, FIXTURE, FIXTURE_TEXT, Value, compare, load, parse};

const FIX: &str = "see crates/gui-bench-app/src/tests/compact_expected.rs; \
                   reproduce: cargo nextest run -p vapors-gui-bench-app compact_expected";

/// The dashboard's line in the fixture's figures.
const DASHBOARD: &str = "compact-counts page=dashboard rows=3000 instances=3002 mounted=3002 \
                         refused_mount=0 refused_style=0 invalidated=0 \
                         materialised_by_mutation=0 late_refusals=0 live=3002";

/// The fixture as committed (`include_str!`).
fn committed() -> super::Expected {
    parse(FIXTURE_TEXT, FIXTURE).unwrap_or_else(|why| panic!("{why}\n{FIX}"))
}

/// `line` with `key=from` replaced by `key=to`, refusing a line without it.
fn with(line: &str, key: &str, from: &str, to: &str) -> String {
    let old = format!(" {key}={from}");
    assert!(line.contains(&old), "{line:?} holds no {old:?}");
    line.replacen(&old, &format!(" {key}={to}"), 1)
}

#[test]
fn the_committed_fixture_holds_every_page_and_size_the_gate_requires_and_no_unresolved_figure() {
    // Given
    let expected = committed();

    // When
    let pages: Vec<(&str, u64)> = expected
        .keys()
        .map(|(page, rows)| (page.as_str(), *rows))
        .collect();
    let unresolved = expected
        .values()
        .flatten()
        .any(|value| *value == Value::Unresolved);

    // Then
    let wanted = [
        ("dashboard", 3000),
        ("dashboard-swept", 3000),
        ("list", 10_000),
        ("list", 1_000_000),
        ("list-swept", 10_000),
        ("list-swept", 1_000_000),
        ("messages", 3000),
        ("messages-swept", 3000),
    ];
    assert_eq!(pages, wanted, "the fixture's pages and sizes\n{FIX}");
    assert!(
        !unresolved,
        "the fixture holds an unresolved figure, which the reader refuses\n{FIX}"
    );
}

#[test]
fn a_missing_fixture_is_refused_naming_its_path() {
    // Given
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/no-such-counts.txt");

    // When
    let refused = load(&path).expect_err("a missing fixture is refused");

    // Then
    assert!(
        refused.contains("no-such-counts.txt") && refused.contains("cannot be read"),
        "{refused}\n{FIX}"
    );
}

#[test]
fn a_wrong_count_fails_naming_page_rows_key_expected_and_got() {
    // Given
    let expected = committed();
    let got = with(
        &with(DASHBOARD, "mounted", "3002", "3001"),
        "refused_mount",
        "0",
        "1",
    );

    // When
    let answer = compare(&expected, &got);

    // Then
    let wanted = vec![
        "dashboard rows 3000: mounted expected 3002, got 3001".to_owned(),
        "dashboard rows 3000: refused_mount expected 0, got 1".to_owned(),
    ];
    assert_eq!(answer, Answer::Mismatch(wanted), "{FIX}");
}

#[test]
fn a_selection_off_count_line_fails_against_the_dashboard() {
    // Given: selection off mounts every instance ordinary and counts none
    let expected = committed();
    let off = with(
        &with(DASHBOARD, "mounted", "3002", "0"),
        "live",
        "3002",
        "0",
    );

    // When
    let answer = compare(&expected, &off);

    // Then: the invariant fails, beside each counter that differs
    let wanted = vec![
        "dashboard rows 3000: mounted + refused_mount 0 != instances 3002".to_owned(),
        "dashboard rows 3000: mounted expected 3002, got 0".to_owned(),
        "dashboard rows 3000: live expected 3002, got 0".to_owned(),
    ];
    assert_eq!(answer, Answer::Mismatch(wanted), "{FIX}");
}

#[test]
fn a_count_line_breaking_an_invariant_fails_naming_it() {
    // Given
    let expected = committed();
    let got = with(DASHBOARD, "late_refusals", "0", "2");

    // When
    let answer = compare(&expected, &got);

    // Then
    let wanted = vec![
        "dashboard rows 3000: late_refusals above 0".to_owned(),
        "dashboard rows 3000: late_refusals expected 0, got 2".to_owned(),
    ];
    assert_eq!(answer, Answer::Mismatch(wanted), "{FIX}");
}

#[test]
fn an_unresolved_fixture_figure_is_refused_and_never_compared() {
    // Given
    let fixture = with(DASHBOARD, "invalidated", "0", "unresolved");
    let expected = parse(&fixture, "fixture").expect("parses");

    // When
    let answer = compare(&expected, DASHBOARD);

    // Then
    let wanted = "dashboard rows 3000: unresolved in the fixture: invalidated".to_owned();
    assert_eq!(answer, Answer::Refused(wanted), "{FIX}");
}

#[test]
fn a_count_line_for_a_page_the_fixture_lacks_or_holding_unresolved_is_refused() {
    // Given
    let expected = committed();
    let cases = [
        with(DASHBOARD, "rows", "3000", "30"),
        with(DASHBOARD, "live", "3002", "unresolved"),
        "compact-counts page=dashboard".to_owned(),
    ];

    // When
    let answers: Vec<Answer> = cases.iter().map(|line| compare(&expected, line)).collect();

    // Then
    let refused = |answer: &Answer| matches!(answer, Answer::Refused(_));
    assert!(answers.iter().all(refused), "{answers:?}\n{FIX}");
}

#[path = "compact_expected_refusals.rs"]
mod refusals;

#[path = "compact_expected_run_tests.rs"]
mod run;
