use super::*;

/// The line vapors-perf's own test holds its output to.
const FIXTURE: &str = include_str!("../../crates/perf/tests/fixtures/microbench-line.txt");

/// The diagnostic line `vapors-microbench` prints after its scenarios'
/// (`crates/perf/src/microbench_search.rs`), which holds no scenario.
const DIAGNOSTIC: &str =
    include_str!("../../crates/perf/tests/fixtures/microbench-diagnostic-line.txt");

#[test]
fn the_fixture_reads_as_its_fields() {
    // Given, When
    let read = line(FIXTURE.trim_end()).expect("reads");

    // Then
    assert_eq!(
        (read.scenario.as_str(), read.orders, read.runs),
        ("hide", 3000, 3)
    );
    assert_eq!(
        (read.instructions, read.wall_us),
        ([20, 10, 30], [200, 300])
    );
    assert_eq!(read.work.len(), 13);
    assert_eq!(read.work[0], ("rows_shown".to_owned(), 101));
    assert_eq!(read.work[12], ("scene_items_built".to_owned(), 113));
}

#[test]
fn only_microbench_lines_are_read() {
    // Given
    let output = format!("   Compiling vapors\n{FIXTURE}warning: a note\n{FIXTURE}");

    // When
    let read = lines(&output).expect("reads");

    // Then
    assert_eq!(read.len(), 2);
}

#[test]
fn a_line_with_a_field_out_of_place_is_refused_naming_it() {
    // Given
    let swapped = FIXTURE
        .trim_end()
        .replacen("orders=3000 runs=3", "runs=3 orders=3000", 1);

    // When
    let refused = line(&swapped).expect_err("refused");

    // Then
    assert!(
        refused.starts_with("a microbench line has runs where orders belongs"),
        "{refused}"
    );
}

#[test]
fn a_line_cut_short_or_with_a_word_for_a_count_is_refused() {
    // Given, When
    let short = line("microbench scenario=hide orders=3000").expect_err("refused");
    let word = line(&FIXTURE.trim_end().replacen("runs=3", "runs=three", 1)).expect_err("refused");

    // Then
    assert!(
        short.starts_with("a microbench line ends before runs"),
        "{short}"
    );
    assert!(
        word.starts_with("a microbench line has \"three\" for a count"),
        "{word}"
    );
}

#[test]
fn lines_of_the_orders_and_runs_asked_for_are_kept_and_others_refused() {
    // Given: the fixture ran 3000 orders and 3 runs
    let read = lines(FIXTURE).expect("reads");

    // When
    let kept = as_asked(read.clone(), 3000, 3);
    let refused = as_asked(read, 3000, 15).expect_err("refused");

    // Then
    assert_eq!(kept.map(|kept| kept.len()), Ok(1));
    assert!(
        refused.starts_with(
            "a microbench line for hide ran 3000 orders and 3 runs, not the 3000 and 15"
        ),
        "{refused}"
    );
}

#[test]
fn the_diagnostic_line_is_no_scenarios_line() {
    // Given
    let output = format!("{FIXTURE}{DIAGNOSTIC}");

    // When
    let read = lines(&output).expect("reads");

    // Then
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].scenario, "hide");
}

#[test]
fn a_line_beginning_microbench_of_neither_kind_is_refused() {
    // Given
    let output = format!("{FIXTURE}microbench-other name=x\n");

    // When
    let refused = lines(&output).expect_err("refused");

    // Then
    assert!(
        refused.contains("begins with neither") && refused.contains("microbench-other name=x"),
        "{refused}"
    );
}
