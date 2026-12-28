use super::*;

const SCENARIO: &str = include_str!("../../crates/perf/tests/fixtures/microbench-line.txt");
const DIAGNOSTIC: &str =
    include_str!("../../crates/perf/tests/fixtures/microbench-diagnostic-line.txt");

#[test]
fn a_tree_process_that_prints_no_search_line_is_refused() {
    // Given: the scenarios' lines and no diagnostic
    let output = SCENARIO;

    // When
    let refused = side_diagnostics("tree", output).expect_err("refused");

    // Then
    assert!(refused.contains("printed 0 "), "{refused}");
}

#[test]
fn a_tree_process_that_prints_the_search_line_once_has_it_kept() {
    // Given
    let output = format!("{SCENARIO}{DIAGNOSTIC}");

    // When
    let found = side_diagnostics("tree", &output);

    // Then
    assert_eq!(found, Ok(vec![DIAGNOSTIC.trim_end()]));
}

#[test]
fn a_base_process_that_prints_no_search_line_is_kept() {
    // Given: a base built before the diagnostic existed
    let output = SCENARIO;

    // When, Then
    assert_eq!(side_diagnostics("base", output), Ok(Vec::new()));
}
