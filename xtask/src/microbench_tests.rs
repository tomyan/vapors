use super::*;

#[test]
fn a_refusal_ends_with_the_command_that_reproduces_it_on_the_short_base() {
    // Given, When
    let line = reproducing(
        "tree round 1 printed no hide line",
        "b0ed978a606ff3bd40b4657e5",
    );

    // Then
    assert_eq!(
        line,
        "tree round 1 printed no hide line; reproduce: cargo xtask microbench --base b0ed978a"
    );
}
