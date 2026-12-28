use super::*;

const FIXTURE: &str =
    include_str!("../../crates/perf/tests/fixtures/microbench-diagnostic-line.txt");

#[test]
fn the_fixture_is_read_and_kept_as_printed() {
    // Given
    let output = format!("microbench scenario=hide\n{FIXTURE}warning: a note\n");

    // When
    let read = diagnostics(&output);

    // Then
    assert_eq!(read, Ok(vec![FIXTURE.trim_end()]));
}

#[test]
fn output_with_no_diagnostic_line_has_none() {
    // Given: a base built before the diagnostic existed prints none
    let output = "microbench scenario=hide\n";

    // When, Then
    assert_eq!(diagnostics(output), Ok(Vec::new()));
}

#[test]
fn a_diagnostic_line_of_another_shape_is_refused_naming_it() {
    // Given
    let cases = [
        (
            "microbench-diagnostic name=renamed_search orders=3000",
            "has 2 fields, not 6",
        ),
        (
            "microbench-diagnostic orders=3000 name=x runs=3 instructions_median=2 \
             instructions_min=1 instructions_max=3",
            "has \"orders=3000\" where name belongs",
        ),
        (
            "microbench-diagnostic name=x orders=many runs=3 instructions_median=2 \
             instructions_min=1 instructions_max=3",
            "has \"orders=many\" where orders belongs",
        ),
    ];

    for (line, why) in cases {
        // When
        let refused = diagnostics(line).expect_err("refused");

        // Then
        assert!(refused.contains(why) && refused.contains(line), "{refused}");
    }
}
