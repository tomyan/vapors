use super::*;

fn args(given: &[&str]) -> Result<(usize, usize), String> {
    arguments(given.iter().map(|arg| (*arg).to_owned()))
}

#[test]
fn two_counts_give_the_orders_and_the_runs() {
    // Given, When, Then
    assert_eq!(args(&["3000", "15"]), Ok((3000, 15)));
}

#[test]
fn a_missing_or_extra_argument_is_refused_naming_the_usage() {
    for given in [&["3000"][..], &["3000", "15", "2"]] {
        // When
        let refused = args(given).expect_err("refused");

        // Then
        assert!(refused.contains(USAGE), "{refused}");
    }
}

#[test]
fn a_zero_or_a_word_is_refused_naming_which_count() {
    // Given, When
    let zero = args(&["0", "15"]).expect_err("refused");
    let word = args(&["3000", "many"]).expect_err("refused");

    // Then
    assert!(zero.starts_with("orders \"0\""), "{zero}");
    assert!(word.starts_with("runs \"many\""), "{word}");
}

#[test]
fn only_the_judged_profile_is_measured() {
    // Given, When, Then
    assert_eq!(judged_build("judged"), Ok(()));
    let refused = judged_build("release").expect_err("refused");
    assert!(refused.contains("the release profile"), "{refused}");
}
