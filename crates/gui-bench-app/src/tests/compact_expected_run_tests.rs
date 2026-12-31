//! A whole run's count lines compared with the fixture: every page and
//! size once, each line as `compare` judges it.
use super::super::{Answer, FIXTURE_TEXT, compare_all};
use super::{DASHBOARD, FIX, committed, with};

/// The committed fixture's lines with `drop` left out and `add` added.
fn run(drop: Option<&str>, add: &[&str]) -> String {
    let kept = FIXTURE_TEXT
        .lines()
        .filter(|line| drop.is_none_or(|page| !line.contains(&format!(" page={page} "))));
    let lines: Vec<&str> = kept.chain(add.iter().copied()).collect();
    lines.join("\n") + "\n"
}

#[test]
fn the_committed_fixture_given_back_as_a_run_matches() {
    // Given
    let expected = committed();

    // When
    let answer = compare_all(&expected, FIXTURE_TEXT, "run");

    // Then
    assert_eq!(answer, Answer::Match, "{FIX}");
}

#[test]
fn a_run_lacking_a_page_the_fixture_holds_is_refused_naming_it() {
    // Given
    let expected = committed();

    // When
    let answer = compare_all(&expected, &run(Some("messages-swept"), &[]), "run");

    // Then
    let wanted = r#"run: the run lacks [("messages-swept", 3000)]"#.to_owned();
    assert_eq!(answer, Answer::Refused(wanted), "{FIX}");
}

#[test]
fn a_run_listing_a_page_twice_is_refused_naming_its_line() {
    // Given
    let expected = committed();

    // When
    let answer = compare_all(&expected, &run(None, &[DASHBOARD]), "run");

    // Then
    let wanted = "run:9: page dashboard rows 3000 appears twice".to_owned();
    assert_eq!(answer, Answer::Refused(wanted), "{FIX}");
}

#[test]
fn a_run_holding_a_page_the_fixture_lacks_is_refused() {
    // Given
    let expected = committed();
    let extra = with(DASHBOARD, "rows", "3000", "30");

    // When
    let answer = compare_all(&expected, &run(None, &[&extra]), "run");

    // Then
    let wanted = "the fixture has no page dashboard rows 30".to_owned();
    assert_eq!(answer, Answer::Refused(wanted), "{FIX}");
}

#[test]
fn a_run_with_a_wrong_count_fails_though_it_also_lacks_a_page() {
    // Given
    let expected = committed();
    let wrong = with(
        &with(DASHBOARD, "live", "3000", "2999"),
        "mounted",
        "3000",
        "2999",
    )
    .replace("refused_mount=0", "refused_mount=1");
    let lines = run(Some("messages"), &[]).replace(DASHBOARD, &wrong);

    // When
    let answer = compare_all(&expected, &lines, "run");

    // Then: a failure outranks the refusal
    let Answer::Mismatch(failures) = answer else {
        panic!("{answer:?} is not a failure\n{FIX}");
    };
    assert_eq!(failures.len(), 3, "{failures:?}\n{FIX}");
}
