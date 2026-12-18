use super::*;

#[test]
fn a_change_is_a_signed_percent_with_two_decimals() {
    // Given, When, Then
    assert_eq!(change(10_000, 10_044), "+0.44%");
    assert_eq!(change(10_000, 9_000), "-10.00%");
    assert_eq!(change(10_000, 10_000), "+0.00%");
    assert_eq!(change(0, 5), "n/a");
}

#[test]
fn a_row_names_the_verdict_and_the_work_that_moved() {
    // Given
    let side = |instructions| Summary {
        instructions,
        spread_bp: 3,
        wall_us: 400,
        work: Vec::new(),
    };
    let row_of = Row {
        scenario: "hide".to_owned(),
        base: side(10_000),
        tree: side(10_200),
        verdict: Verdict::Rose(200),
        moved: vec![("boxes_laid_out".to_owned(), 69, 129)],
    };

    // When
    let line = row(&row_of);

    // Then
    assert!(line.starts_with("hide "), "{line}");
    assert!(line.contains("+2.00%"), "{line}");
    assert!(line.contains("ROSE"), "{line}");
    assert!(line.ends_with("boxes_laid_out 69->129"), "{line}");
}
