use super::*;

fn line(scenario: &str, instructions: u64, work: u64) -> Line {
    Line {
        scenario: scenario.to_owned(),
        orders: 3000,
        runs: 15,
        instructions: [instructions, instructions, instructions],
        wall_us: [100, 120],
        work: vec![("boxes_laid_out".to_owned(), work)],
    }
}

fn summary_of(instructions: u64, spread_bp: u64) -> Summary {
    Summary {
        instructions,
        spread_bp,
        wall_us: 100,
        work: vec![("boxes_laid_out".to_owned(), 5)],
    }
}

#[test]
fn a_summary_is_the_median_and_spread_of_the_round_medians() {
    // Given: three rounds of hide, medians 1000, 1010 and 1004
    let rounds = vec![
        vec![line("hide", 1000, 5)],
        vec![line("hide", 1010, 5)],
        vec![line("hide", 1004, 5)],
    ];

    // When
    let summary = summary("base", "hide", &rounds).expect("summarised");

    // Then: spread (1010 − 1000) / 1004 = 99 bp
    assert_eq!((summary.instructions, summary.spread_bp), (1004, 99));
}

#[test]
fn a_round_with_other_work_is_refused() {
    // Given
    let rounds = vec![vec![line("hide", 1000, 5)], vec![line("hide", 1000, 6)]];

    // When
    let refused = summary("tree", "hide", &rounds).expect_err("refused");

    // Then
    assert!(
        refused.starts_with("tree hide did other work in round 1"),
        "{refused}"
    );
}

#[test]
fn a_round_missing_the_scenario_is_refused() {
    // Given
    let rounds = vec![vec![line("hide", 1000, 5)], vec![line("show", 1000, 5)]];

    // When
    let refused = summary("base", "hide", &rounds).expect_err("refused");

    // Then
    assert!(
        refused.starts_with("base round 1 printed no hide line; fix:"),
        "{refused}"
    );
}

#[test]
fn a_rise_over_the_limit_fails_and_one_within_it_holds() {
    // Given
    let base = summary_of(10_000, 0);
    let over = summary_of(10_000 + MAX_RISE_BP + 1, 0);
    let within = summary_of(10_000 + MAX_RISE_BP, 0);
    let below = summary_of(9_000, 0);

    // When, Then
    assert_eq!(verdict(&base, &over), Verdict::Rose(MAX_RISE_BP + 1));
    assert_eq!(verdict(&base, &within), Verdict::Held);
    assert_eq!(verdict(&base, &below), Verdict::Held);
}

#[test]
fn a_side_spread_over_the_limit_withholds_the_verdict() {
    // Given: a rise that would fail, on a noisy base
    let base = summary_of(10_000, MAX_SPREAD_BP + 1);
    let tree = summary_of(20_000, 0);

    // When
    let judged = verdict(&base, &tree);

    // Then
    assert!(matches!(judged, Verdict::Withheld(_)), "{judged:?}");
}

#[test]
fn work_counts_that_moved_are_listed_and_other_counts_are_refused() {
    // Given
    let base = summary_of(1, 0);
    let moved = Summary {
        work: vec![("boxes_laid_out".to_owned(), 9)],
        ..summary_of(1, 0)
    };
    let renamed = Summary {
        work: vec![("boxes_built".to_owned(), 5)],
        ..summary_of(1, 0)
    };

    // When, Then
    assert_eq!(
        work_moved(&base, &moved),
        Ok(vec![("boxes_laid_out".to_owned(), 5, 9)])
    );
    assert!(work_moved(&base, &renamed).is_err());
}

#[test]
fn a_round_that_counted_no_instructions_is_refused() {
    // Given
    let rounds = vec![vec![line("hide", 1000, 5)], vec![line("hide", 0, 5)]];

    // When
    let refused = summary("tree", "hide", &rounds).expect_err("refused");

    // Then
    assert!(
        refused.starts_with("tree hide counted 0 instructions"),
        "{refused}"
    );
}

#[test]
fn the_scenarios_are_the_base_first_rounds_when_every_round_agrees() {
    // Given
    let round = || vec![line("hide", 1, 5), line("show", 1, 5)];

    // When
    let names = scenarios(&[round(), round()], &[round(), round()]);

    // Then
    assert_eq!(names, Ok(vec!["hide".to_owned(), "show".to_owned()]));
}

#[test]
fn no_scenarios_or_a_round_with_other_scenarios_is_refused() {
    // Given
    let base = vec![vec![line("hide", 1, 5)]];
    let extra = vec![vec![line("hide", 1, 5), line("sixth", 1, 5)]];

    // When
    let empty = scenarios(&[Vec::new()], &base).expect_err("refused");
    let other = scenarios(&base, &extra).expect_err("refused");

    // Then
    assert!(
        empty.starts_with("the base's first round printed no scenarios"),
        "{empty}"
    );
    assert!(
        other.starts_with("tree round 0 printed the scenarios"),
        "{other}"
    );
}

#[test]
fn a_later_round_with_other_scenarios_is_named_by_its_own_side_and_round() {
    // Given: two good base rounds, then a tree whose second round adds one
    let good = || vec![line("hide", 1, 5)];
    let base = [good(), good()];
    let tree = [good(), vec![line("hide", 1, 5), line("sixth", 1, 5)]];
    let bad_base = [good(), Vec::new()];

    // When
    let tree_refused = scenarios(&base, &tree).expect_err("refused");
    let base_refused = scenarios(&bad_base, &tree[..1]).expect_err("refused");

    // Then
    assert!(
        tree_refused.starts_with("tree round 1 printed"),
        "{tree_refused}"
    );
    assert!(
        base_refused.starts_with("base round 1 printed"),
        "{base_refused}"
    );
}
