use super::*;

/// `/proc/stat` lines in its shape: `user nice system idle iowait irq
/// softirq steal guest guest_nice`.
fn stat(lines: &[(usize, u64, u64)]) -> String {
    let mut text = "cpu  1 0 0 1 0 0 0 0 0 0\n".to_owned();
    for (cpu, user, idle) in lines {
        text += &[
            "cpu",
            &cpu.to_string(),
            " ",
            &user.to_string(),
            " 0 0 ",
            &idle.to_string(),
        ]
        .concat();
        text += " 0 0 0 0 0 0\n";
    }
    text + "intr 5 0\n"
}

#[test]
fn a_cpu_list_reads_commas_and_ranges() {
    // Given, When, Then
    assert_eq!(cpu_list("0,6\n"), Ok(vec![0, 6]));
    assert_eq!(cpu_list("2-3,8"), Ok(vec![2, 3, 8]));
    assert!(cpu_list("2,x").expect_err("refused").contains("\"x\""));
}

#[test]
fn each_physical_core_is_listed_once() {
    // Given: CPUs 0, 1, 6 and 7, two cores of two siblings each
    let lists = ["0,6", "1,7", "0,6", "1,7"].map(str::to_owned);

    // When
    let cores = cores(&lists);

    // Then
    assert_eq!(cores, Ok(vec![vec![0, 6], vec![1, 7]]));
}

#[test]
fn busy_ticks_leave_out_idle_and_iowait() {
    // Given
    let text = "cpu3 10 1 2 100 7 3 4 5 0 0\n";

    // When
    let read = ticks(text).expect("reads");

    // Then: busy 10+1+2+3+4+5, total also 100 idle and 7 iowait
    assert_eq!(read.get(&3), Some(&(25, 132)));
}

#[test]
fn a_short_proc_stat_line_is_refused() {
    // Given, When
    let refused = ticks("cpu1 1 2 3\n").expect_err("refused");

    // Then
    assert!(
        refused.starts_with("a /proc/stat line with fewer than 8 counts"),
        "{refused}"
    );
}

#[test]
fn the_least_busy_core_without_cpu_0_is_chosen() {
    // Given: core 0,2 idle but holds CPU 0; core 1,3 busier than core 4,5
    let cores = vec![vec![0, 2], vec![1, 3], vec![4, 5]];
    let before = ticks(&stat(&[
        (0, 0, 0),
        (1, 0, 0),
        (2, 0, 0),
        (3, 0, 0),
        (4, 0, 0),
        (5, 0, 0),
    ]))
    .expect("reads");
    let after = ticks(&stat(&[
        (0, 0, 9),
        (1, 50, 0),
        (2, 0, 9),
        (3, 1, 0),
        (4, 20, 0),
        (5, 20, 0),
    ]))
    .expect("reads");

    // When
    let chosen = choose(&cores, &[0, 1, 2, 3, 4, 5], (&before, &after));

    // Then
    assert_eq!(
        chosen,
        Ok(Reservation {
            cpu: 4,
            sibling: Some(5)
        })
    );
}

#[test]
fn a_machine_with_only_cpu_0s_core_is_refused() {
    // Given
    let reading = ticks(&stat(&[(0, 0, 0), (1, 0, 0)])).expect("reads");

    // When
    let refused = choose(&[vec![0, 1]], &[0, 1], (&reading, &reading)).expect_err("refused");

    // Then
    assert!(
        refused.starts_with("no physical core but CPU 0's"),
        "{refused}"
    );
}

#[test]
fn only_a_core_whose_cpus_are_all_allowed_is_chosen() {
    // Given: core 4,5 is idle, but CPU 5 is outside the mask
    let cores = vec![vec![0, 2], vec![1, 3], vec![4, 5]];
    let before = ticks(&stat(&[(1, 0, 0), (3, 0, 0), (4, 0, 0), (5, 0, 0)])).expect("reads");
    let after = ticks(&stat(&[(1, 50, 0), (3, 50, 0), (4, 0, 9), (5, 0, 9)])).expect("reads");

    // When
    let chosen = choose(&cores, &[0, 1, 2, 3, 4], (&before, &after));
    let refused = choose(&cores, &[0, 2, 4], (&before, &after)).expect_err("refused");

    // Then
    assert_eq!(
        chosen,
        Ok(Reservation {
            cpu: 1,
            sibling: Some(3)
        })
    );
    assert!(refused.contains("allowed: [0, 2, 4]"), "{refused}");
}
