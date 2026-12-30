//! The compact verdict (`layout/region_style.rs` `node_free_verdict`):
//! one answer per clause E3 to E7 from a compact row's used styles,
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
        let (answer, root) = verdict_of(css);
        assert_eq!(answer, Err(why(root)), "{clause}\n{FIX}");
    }
}

#[test]
fn an_inline_member_refuses_its_row() {
    let (answer, root) = verdict_of(".cell { position: static; display: inline; }");
    assert_eq!(answer, Err(Refused::Inline(root)), "E7\n{FIX}");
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
#[should_panic(expected = "is refused as a region (Rounded(")]
fn the_proof_mode_still_panics_on_a_row_the_verdict_refuses() {
    // Given: a proof page whose rows E4 refuses; production selection
    // would make them ordinary, the proof mode has no fallback (T3)
    let (mut doc, _) = page(".row { border-radius: 4px; }", true, 1);

    // When
    let _ = doc.update(viewport());
}
