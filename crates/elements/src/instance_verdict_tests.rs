//! The compact verdict (`layout/region_style.rs` `node_free_verdict`):
//! one answer per clause E3 to E7 from a compact row's used styles (in
//! the proof mode, the update's refusal names it),
//! `Unstyled` while the root has none, and members under a hidden
//! element not judged. Layout's `node_free_root` asks the same function.

use vapors_dom::NodeId;

use super::test_page::{page, viewport};
use crate::document::Document;
use crate::layout::region::Refused;
use crate::layout::region::guard_style::{Verdict, node_free_verdict};

const FIX: &str = "see crates/elements/src/layout/region_style.rs (node_free_verdict); reproduce: cargo nextest run \
    -p vapors-elements --features e712-node-free instance::verdict_tests";

/// The verdict on the one compact row of `css`'s page after its style
/// pass, and the row's root.
fn verdict_of(css: &str) -> (Result<Verdict, Refused>, NodeId) {
    let (mut doc, roots) = page(css, true, 1);
    doc.styled_for_tests(viewport()).expect("the page styles");
    let root = roots[0];
    (verdict(&doc, root, true), root)
}

/// The proof mode's refusal of the one compact row of `css`'s page: the
/// style pass asks the verdict and fails the update with its reason, and
/// the row's root.
fn refusal_of(css: &str) -> (String, NodeId) {
    let (mut doc, roots) = page(css, true, 1);
    let errors = doc
        .styled_for_tests(viewport())
        .expect_err("the verdict refuses the row");
    (format!("{errors:?}"), roots[0])
}

/// Asserts the proof mode's refusal of `css`'s row names `why`.
fn assert_refused(css: &str, why: fn(NodeId) -> Refused, clause: &str) {
    let (errors, root) = refusal_of(css);
    let named = format!("is refused as a region ({:?})", why(root));
    assert!(errors.contains(&named), "{clause}: {errors}\n{FIX}");
}

fn verdict(doc: &Document, root: NodeId, with_root_style: bool) -> Result<Verdict, Refused> {
    let used = doc.kept.as_ref().and_then(|kept| kept.used.get(&root));
    let instance = doc
        .arena
        .get(root, "verdict")
        .element()
        .and_then(|element| element.instance.as_ref())
        .expect("a compact root's instance");
    node_free_verdict(
        root,
        used.filter(|_| with_root_style).map(|u| &**u),
        instance,
    )
}

#[test]
fn a_plain_compact_row_is_admitted() {
    assert_eq!(verdict_of("").0, Ok(Verdict::Admitted), "{FIX}");
}

#[test]
fn a_compact_root_with_no_used_style_is_unstyled_not_admitted() {
    // Given: a styled page; When: the root's style is withheld
    let (mut doc, roots) = page("", true, 1);
    doc.styled_for_tests(viewport()).expect("the page styles");

    // Then: E6 answers on its own
    assert_eq!(
        verdict(&doc, roots[0], false),
        Ok(Verdict::Unstyled),
        "{FIX}"
    );
}

/// A clause's name, the rule that meets it, and its refusal of a root.
type Clause = (&'static str, &'static str, fn(NodeId) -> Refused);

#[test]
fn each_clause_e3_to_e7_refuses_its_row() {
    let cases: [Clause; 7] = [
        (
            "E3 root clips",
            ".row { overflow: hidden; }",
            Refused::Clips,
        ),
        (
            "E3 root scrolls",
            ".row { overflow: auto; }",
            Refused::Clips,
        ),
        (
            "E4 root rounded",
            ".row { border-radius: 4px; }",
            Refused::Rounded,
        ),
        (
            "E5 stacking member",
            ".cell { z-index: 1; }",
            Refused::Stacking,
        ),
        (
            "E5 auto layer under a static root",
            ".row { position: static; }",
            Refused::Layer,
        ),
        (
            "E5 member clips",
            ".cell { overflow: hidden; }",
            Refused::Clips,
        ),
        (
            "E5 member outline",
            ".cell { outline: 1px solid red; }",
            Refused::Outline,
        ),
    ];
    for (clause, css, why) in cases {
        assert_refused(css, why, clause);
    }
}

#[test]
fn an_inline_member_refuses_its_row() {
    assert_refused(
        ".cell { position: static; display: inline; }",
        Refused::Inline,
        "E7",
    );
}

#[test]
fn a_hidden_member_that_clips_is_not_judged() {
    let (answer, _) = verdict_of(".cell { display: none; overflow: hidden; }");
    assert_eq!(
        answer,
        Ok(Verdict::Admitted),
        "M2: hidden members are not judged\n{FIX}"
    );
}

#[test]
fn the_proof_mode_refuses_a_row_the_verdict_refuses_as_an_update_error() {
    // Given: a proof page whose rows E4 refuses; production selection
    // would make them ordinary, the proof mode has no fallback (T3)
    let (mut doc, _) = page(".row { border-radius: 4px; }", true, 1);

    // When
    let errors = doc.update(viewport()).err().expect("the row is refused");

    // Then: refused before layout, naming the reason
    assert!(
        format!("{errors:?}").contains("is refused as a region (Rounded("),
        "{errors:?}\n{FIX}"
    );
}
