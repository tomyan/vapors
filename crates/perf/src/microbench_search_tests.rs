use super::*;

/// The line both this crate and xtask's parser test hold to.
const FIXTURE: &str = include_str!("../tests/fixtures/microbench-diagnostic-line.txt");

#[test]
fn the_searchs_line_is_the_fixture_xtask_reads() {
    // Given: a median by nearest rank (20) of synthetic counts
    let searched = Searched {
        orders: 3000,
        instructions: vec![30, 10, 20],
    };

    // When
    let line = search_line(&searched);

    // Then
    assert_eq!(line, Ok(FIXTURE.trim_end().to_owned()));
}

#[test]
fn a_search_with_no_kept_runs_is_refused() {
    // Given
    let searched = Searched {
        orders: 3000,
        instructions: Vec::new(),
    };

    // When
    let line = search_line(&searched);

    // Then
    assert_eq!(
        line,
        Err("the renamed scenario's search kept no runs".to_owned())
    );
}
