use super::*;

#[test]
fn the_allowed_cpus_are_read_from_proc_self_status() {
    // Given
    let status = "Name:\txtask\nCpus_allowed:\tfff\nCpus_allowed_list:\t0-3,8\nMems_allowed:\t1\n";

    // When, Then
    assert_eq!(allowed_cpus(status), Ok(vec![0, 1, 2, 3, 8]));
}

#[test]
fn a_status_without_the_allowed_list_is_refused() {
    // Given, When
    let refused = allowed_cpus("Name:\txtask\n").expect_err("refused");

    // Then
    assert!(refused.contains("no Cpus_allowed_list line"), "{refused}");
}

#[test]
fn the_quiet_hold_outlasts_every_process_at_its_deadline() {
    // Given, When, Then: 8 processes of 3 minutes, the preflight and a minute
    assert_eq!(HOLD.as_secs(), 8 * 180 + 5 + 60);
}
