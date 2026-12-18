use super::*;

fn measured(boxes_laid_out: usize) -> Measured {
    Measured {
        scenario: Scenario::Renamed,
        orders: 3000,
        work: work(boxes_laid_out),
        instructions: Vec::new(),
        wall: Vec::new(),
    }
}

fn work(boxes_laid_out: usize) -> Work {
    Work {
        rows_shown: 3000,
        elements_restyled: 0,
        boxes_built: 2,
        layout_calls: 51,
        boxes_laid_out,
        children_edited: 0,
        children_edits_declined: 0,
        order_splices: 0,
        order_walks: 0,
        boxes_placed: 10,
        boxes_painted: 3,
        boxes_shifted: 0,
        scene_items_built: 1,
    }
}

#[test]
fn a_run_with_the_first_runs_work_is_kept() {
    // Given, When, Then
    assert_eq!(same_work(&measured(21), 4, &work(21)), Ok(()));
}

#[test]
fn a_run_with_other_work_is_refused_naming_the_scenario_and_run() {
    // Given, When
    let refused = same_work(&measured(21), 4, &work(22)).expect_err("refused");

    // Then
    assert!(
        refused.starts_with("renamed on 3000 orders did other work in run 4 than in run 0"),
        "{refused}"
    );
}
