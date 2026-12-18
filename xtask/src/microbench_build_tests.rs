use super::*;

#[test]
fn a_tree_without_changes_is_its_commit() {
    // Given, When, Then
    assert_eq!(clean_revision("abc123", "\n"), Ok("abc123".to_owned()));
}

#[test]
fn a_tree_with_changes_is_refused_naming_this_command() {
    // Given
    let changes = " M xtask/src/main.rs\n";

    // When
    let refused = clean_revision("abc123", changes).expect_err("refused");

    // Then
    assert!(
        refused.ends_with("rerun `cargo xtask microbench`"),
        "{refused}"
    );
}
