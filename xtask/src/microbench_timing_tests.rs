use std::collections::BTreeSet;
use std::time::Duration;

use super::*;

const AT: Reservation = Reservation {
    cpu: 4,
    sibling: Some(10),
};

/// A process watched for 10 s (1000 ticks) on CPU 4 alone, using 990
/// ticks itself, at 3500 MHz.
fn watched() -> Watched {
    Watched {
        passed: true,
        wall: Duration::from_secs(10),
        cpus_seen: BTreeSet::from([4]),
        own_ticks: 990,
        reserved_busy: 1000,
        sibling_busy: 20,
        mhz: vec![3500, 3500, 3490],
        ..Watched::default()
    }
}

fn process(side: &'static str, round: usize, watched: Watched) -> Process {
    Process {
        side,
        round,
        lines: Vec::new(),
        watched,
    }
}

#[test]
fn interference_is_others_share_of_the_reserved_cpu_and_its_sibling() {
    // Given, When, Then: 10 of 1000 ticks on the CPU, 20 on the sibling
    assert_eq!(interference_bp(&watched()), [100, 200]);
}

#[test]
fn a_clean_run_has_no_doubts() {
    // Given
    let processes = [process("base", 0, watched()), process("tree", 0, watched())];

    // When, Then
    assert_eq!(run_doubts(&processes, AT), Vec::<String>::new());
}

#[test]
fn leaving_the_cpu_heavy_interference_or_no_clock_is_a_doubt() {
    // Given
    let moved = Watched {
        cpus_seen: BTreeSet::from([4, 5]),
        ..watched()
    };
    let crowded = Watched {
        sibling_busy: 600,
        ..watched()
    };
    let unclocked = Watched {
        mhz: Vec::new(),
        ..watched()
    };

    // When
    let doubts = run_doubts(
        &[
            process("base", 0, moved),
            process("tree", 0, crowded),
            process("base", 1, unclocked),
        ],
        AT,
    );

    // Then
    assert!(
        doubts[0].starts_with("base round 0 was seen on CPUs {4, 5}"),
        "{doubts:?}"
    );
    assert!(
        doubts[1].starts_with("tree round 0: other work took 100 bp"),
        "{doubts:?}"
    );
    assert_eq!(
        doubts[2],
        "base round 1: the reserved CPU's clock was not read"
    );
}

#[test]
fn a_clock_that_drifts_between_processes_is_a_doubt() {
    // Given: medians 3500 and 3000 MHz
    let slow = Watched {
        mhz: vec![3000],
        ..watched()
    };

    // When
    let doubts = run_doubts(
        &[process("base", 0, watched()), process("tree", 0, slow)],
        AT,
    );

    // Then
    assert_eq!(doubts.len(), 1, "{doubts:?}");
    assert!(
        doubts[0].starts_with("the reserved CPU's median clock ranged 3000..3500 MHz"),
        "{doubts:?}"
    );
}

#[test]
fn a_change_past_the_effect_is_slower_or_faster_and_within_it_the_same() {
    // Given, When, Then
    assert_eq!(timing((10_000, 10), (10_300, 10), &[]), Timing::Slower(300));
    assert_eq!(timing((10_000, 10), (9_700, 10), &[]), Timing::Faster(300));
    assert_eq!(
        timing((10_000, 10), (10_000 + MIN_EFFECT_BP, 10), &[]),
        Timing::Same
    );
}

#[test]
fn a_doubt_a_wide_spread_or_a_zero_base_withholds() {
    // Given
    let doubts = vec!["base round 0 was seen on CPUs {4, 5}, not only 4".to_owned()];

    // When, Then
    assert_eq!(
        timing((10_000, 10), (20_000, 10), &doubts),
        Timing::Withheld(doubts[0].clone())
    );
    assert!(matches!(
        timing((10_000, MIN_EFFECT_BP / 2), (20_000, 0), &[]),
        Timing::Withheld(_)
    ));
    assert!(matches!(timing((0, 0), (5, 0), &[]), Timing::Withheld(_)));
}
