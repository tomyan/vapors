//! Overriders static facts show cannot match (E600-S3go): the user-agent
//! `[hidden]` and `:focus-visible` rules leave `display` and
//! `outline-style` decided at run time on every element, but an element
//! with no `hidden` attribute, literal or bound, never matches the first,
//! and one with no `tabindex`, literal or bound, never takes focus (no
//! member tag is focusable, `region_judge.rs` `PLAIN_TAGS`). A bound or
//! literal attribute still blocks the mark.

use super::tests::marks_in;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/compiler/src/codegen/region_unmatched.rs; reproduce: cargo nextest run -p vapors-compiler region_select::unmatched";

const OTHER: (&str, &str) = (
    "other.wisp",
    "<style>.x { color: red; }</style><div class=\"x\"></div>",
);

/// The marks and the reasons of `card.wisp` holding `text`.
fn judged(text: &str) -> (usize, Vec<&'static str>) {
    let found = marks_in(&[("card.wisp", text), OTHER]);
    (
        found.counts.marked,
        found.counts.reasons.into_iter().collect(),
    )
}

#[test]
fn a_plain_subtree_is_marked_despite_the_user_agents_hidden_and_focus_rules() {
    // When: neither member has a hidden or tabindex attribute
    let marks = judged("<div><div><div>a</div></div></div>");

    // Then
    assert_eq!(marks, (1, vec![]), "{FIX}");
}

#[test]
fn a_bound_hidden_attribute_still_blocks_the_mark() {
    // When: `[hidden]` can match the member at run time
    let marks = judged("<script>let gone = false;</script>\n<div><div hidden={gone}></div></div>");

    // Then
    assert_eq!(marks, (0, vec!["display"]), "{FIX}");
}

#[test]
fn a_bound_or_literal_tabindex_still_blocks_the_mark() {
    for member in ["<div tabindex={at}></div>", "<div tabindex=\"0\"></div>"] {
        // When: the member can take focus, so `:focus-visible` can match it
        let marks = judged(&format!(
            "<script>let at = 0;</script>\n<div>{member}</div>"
        ));

        // Then
        assert_eq!(marks, (0, vec!["outline-style"]), "{member}; {FIX}");
    }
}

#[test]
fn one_overrider_that_can_match_blocks_the_mark_beside_one_that_cannot() {
    // When: `display` has two overriders, the user agent's `[hidden]`,
    // which cannot match, and a class toggle's, which can
    let style = "<style>.m.on { display: flex; }</style>\n";
    let marks = judged(&format!(
        "{style}<script>let on = true;</script>\n<div><div class=\"m\" class:on={{on}}></div></div>"
    ));

    // Then
    assert_eq!(marks, (0, vec!["display"]), "{FIX}");
}
