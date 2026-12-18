use std::time::Duration;

use vapors_gui_bench_app::microbench::{Scenario, Work};

use super::*;

/// The line both this crate and xtask's parser hold to.
const FIXTURE: &str = include_str!("../tests/fixtures/microbench-line.txt");

fn measured(instructions: Vec<u64>, wall_us: &[u64]) -> Measured {
    Measured {
        scenario: Scenario::Hide,
        orders: 3000,
        // Synthetic counts, 101 to 113, so the fixture is not read as data.
        work: Work {
            rows_shown: 101,
            elements_restyled: 102,
            boxes_built: 103,
            layout_calls: 104,
            boxes_laid_out: 105,
            children_edited: 106,
            children_edits_declined: 107,
            order_splices: 108,
            order_walks: 109,
            boxes_placed: 110,
            boxes_painted: 111,
            boxes_shifted: 112,
            scene_items_built: 113,
        },
        instructions,
        wall: wall_us.iter().copied().map(Duration::from_micros).collect(),
    }
}

#[test]
fn a_scenarios_line_is_the_fixture_xtask_reads() {
    // Given: medians by nearest rank (20 and 200), p95 the largest of 3
    let measured = measured(vec![30, 10, 20], &[300, 100, 200]);

    // When
    let line = line(&measured);

    // Then
    assert_eq!(line, Ok(FIXTURE.trim_end().to_owned()));
}

#[test]
fn a_scenario_with_no_kept_runs_is_refused() {
    // Given
    let measured = measured(Vec::new(), &[]);

    // When
    let line = line(&measured);

    // Then
    assert_eq!(line, Err("hide kept no runs".to_owned()));
}
