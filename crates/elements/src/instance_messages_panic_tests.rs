//! A node-free row the region guard refuses for its root's own style,
//! as the Messages page's cards are (`border-radius` with a
//! `box-shadow`): the proof mode's update must refuse it, as it refuses
//! a rule the style pass cannot hold (`instance_risk_tests.rs`), not
//! panic while laying it out (`layout/region_build.rs`
//! `node_free_root`).

use super::test_page::{FIX, page, refusal, viewport};

const REPRODUCE: &str = "reproduce with `cargo test -p vapors-elements --features e712-node-free \
    --lib instance::messages_panic_tests`";

/// The refusal of `css`'s node-free page, which must name `what`.
fn refused_naming(css: &str, what: &str) {
    let why = refusal(css);
    assert!(
        why.contains(what),
        "{css:?}: the refusal does not name {what:?}: {why}\n{FIX}\n{REPRODUCE}"
    );
}

#[test]
fn a_rounded_node_free_row_is_refused_by_the_update() {
    // Given, When, Then
    refused_naming(".row { border-radius: 12px; }", "Rounded");
}

#[test]
fn a_node_free_row_styled_as_a_message_card_is_refused_by_the_update() {
    // Given: the card's rounded corners and shadow, on the row's root
    let css = ".row { border-radius: 12px; box-shadow: 0 1px 3px rgb(0 0 0 / 0.2); }";

    // When, Then
    refused_naming(css, "Rounded");
}

#[test]
fn a_node_free_row_that_clips_its_members_is_refused_by_the_update() {
    // Given, When, Then
    refused_naming(".row { overflow: hidden; }", "Clips");
}

#[test]
fn a_node_free_row_whose_member_draws_an_outline_is_refused_by_the_update() {
    // Given, When, Then: a member's refusal (`template_member`), not
    // the root's
    refused_naming(".cell { outline: 1px solid rgb(9 9 9); }", "Outline");
}

#[test]
fn the_same_rounded_row_mounted_node_by_node_updates() {
    // Given
    let (mut doc, _) = page(".row { border-radius: 12px; }", false, 2);

    // When
    let updated = doc.update(viewport());

    // Then: the refusal is the proof mode's alone
    let errors = updated.err();
    assert!(errors.is_none(), "{errors:?}\n{REPRODUCE}");
}
