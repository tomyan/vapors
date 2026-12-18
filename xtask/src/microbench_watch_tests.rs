use super::*;

/// A `/proc/<pid>/stat` line whose comm holds a space and a `)`.
const STAT: &str = "4242 (vapors (x) y) R 1 4242 4242 0 -1 4194304 100 0 0 0 \
                    731 12 0 0 20 0 1 0 900 1000 200 18446744073709551615 1 1 0 0 0 0 0 0 0 0 0 \
                    0 17 9 0 0 0 0 0";

#[test]
fn the_comm_and_fields_are_split_at_the_last_parenthesis() {
    // Given, When
    let (comm, fields) = stat_fields(STAT).expect("reads");

    // Then: field 3 is the state
    assert_eq!((comm, fields[0]), ("vapors (x) y", "R"));
}

#[test]
fn utime_stime_and_the_last_cpu_are_fields_14_15_and_39() {
    // Given, When, Then
    assert_eq!(stat_field(STAT, 14), Ok(731));
    assert_eq!(stat_field(STAT, 15), Ok(12));
    assert_eq!(stat_field(STAT, 39), Ok(9));
}

#[test]
fn a_stat_line_too_short_for_the_field_is_refused() {
    // Given, When
    let refused = stat_field("1 (x) R 1", 39).expect_err("refused");

    // Then
    assert!(
        refused.starts_with("field 39 of a stat line is missing"),
        "{refused}"
    );
}
