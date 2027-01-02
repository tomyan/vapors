//! Each malformed fixture the reader refuses, naming the fixture's line.
use super::super::parse;
use super::{DASHBOARD, FIX, with};

/// The list's two sizes, both mounting 19 rows.
const LIST: [&str; 2] = [
    "compact-counts page=list rows=10000 instances=19 mounted=19 refused_mount=0 refused_style=0 \
     invalidated=0 materialised_by_mutation=0 late_refusals=0 live=19",
    "compact-counts page=list rows=1000000 instances=19 mounted=19 refused_mount=0 refused_style=0 \
     invalidated=0 materialised_by_mutation=0 late_refusals=0 live=19",
];

/// Each case's fixture, the line its fault is on, and the fault.
type Cases = Vec<(String, usize, &'static str)>;

#[test]
fn a_fixture_line_outside_the_format_is_refused_naming_its_line_and_the_fault() {
    // Given
    let cases: Cases = vec![
        (
            format!("# recorded by hand\n{DASHBOARD}\n"),
            1,
            "not a compact-counts line",
        ),
        (format!("{DASHBOARD}\n\n"), 2, "not a compact-counts line"),
        (
            DASHBOARD.replace(" late_refusals=0", ""),
            1,
            "key late_refusals missing",
        ),
        (format!("{DASHBOARD} live=3002"), 1, "key live repeated"),
        (
            format!("{DASHBOARD} window=1280x800"),
            1,
            "unknown key window",
        ),
        (
            with(DASHBOARD, "page", "dashboard", "overview"),
            1,
            "page \"overview\"",
        ),
        (
            with(DASHBOARD, "mounted", "3002", "3e3"),
            1,
            "is not a decimal or `unresolved`",
        ),
        (
            with(DASHBOARD, "live", "3002", "3002\r"),
            1,
            "is not a decimal",
        ),
    ];

    // When, Then
    assert_refused(cases);
}

#[test]
fn a_fixture_line_no_correct_build_gives_or_given_twice_is_refused_naming_its_line() {
    // Given
    let cases: Cases = vec![
        (format!("{DASHBOARD}\n{DASHBOARD}\n"), 2, "appears twice"),
        (
            with(DASHBOARD, "instances", "3002", "2999"),
            1,
            "!= instances 2999",
        ),
        (
            with(DASHBOARD, "late_refusals", "0", "1"),
            1,
            "late_refusals above 0",
        ),
        (
            with(
                &with(DASHBOARD, "mounted", "3002", "0"),
                "instances",
                "3002",
                "0",
            )
            .replace("live=3002", "live=0"),
            1,
            "live 0 on dashboard",
        ),
    ];

    // When, Then
    assert_refused(cases);
}

/// Each case's fixture is refused at its line, naming its fault.
fn assert_refused(cases: Cases) {
    for (fixture, line, fault) in cases {
        let refused = parse(&fixture, "fixture").expect_err("a malformed fixture is refused");
        let at = format!("fixture:{line}: ");
        assert!(
            refused.starts_with(&at) && refused.contains(fault),
            "{fixture:?} gave {refused:?}, wanted {at}…{fault}\n{FIX}"
        );
    }
}

#[test]
fn a_fixture_whose_list_mounts_more_rows_at_more_data_is_refused() {
    // Given
    let grown = with(
        &with(LIST[1], "instances", "19", "20"),
        "mounted",
        "19",
        "20",
    )
    .replace("live=19", "live=20");
    let fixture = format!("{}\n{grown}\n", LIST[0]);

    // When
    let refused =
        parse(&fixture, "fixture").expect_err("a list that grows with its data is refused");

    // Then
    assert!(
        refused.contains("list mounted differs by data size"),
        "{refused}\n{FIX}"
    );
}
