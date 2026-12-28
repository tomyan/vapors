//! The region marks the compiler finds (E559 P2 slice 2): the largest
//! elements whose subtree the styles analysis fixes eligible, by general
//! rules over tags, the template's shape and the winners; with each
//! element that makes no mark counted by why.

use super::{MarkCounts, RegionMarks, marks};
use crate::codegen::key_winners::Winners;
use crate::source::Source;
use crate::styles::CrateSheets;

/// Where a failure here points, and how to rerun it.
pub(super) const FIX: &str = "see crates/compiler/src/codegen/region_select.rs and region_judge.rs; reproduce: cargo nextest run -p vapors-compiler region_select";

/// A second component, so that the crate has other sheets to judge with.
const OTHER: (&str, &str) = (
    "other.wisp",
    "<style>.x { color: red; }</style><div class=\"x\"></div>",
);

/// The marks of the first of `files`, with the others as the crate's sheets.
pub(super) fn marks_in(files: &[(&str, &str)]) -> RegionMarks {
    let parsed: Vec<_> = files
        .iter()
        .map(|(path, text)| crate::parse_str(path, text).expect("parses"))
        .collect();
    let component = &parsed[0];
    let others = CrateSheets::of(&parsed).others_for(component);
    let analysis = crate::styles::analyse(component, &others.sheets).expect("analyses");
    let hashes = others.hashes_for(component);
    let styled = (
        component.style.as_ref().and(component.scope.as_deref()),
        component.style.is_some(),
    );
    let winners = Winners::new(&analysis, &hashes, styled);
    marks(
        &component.template.children,
        &winners,
        &Source::new(&component.path, &component.text),
    )
}

/// The marks of `card.wisp` holding `style` and `template`.
pub(super) fn card(style: &str, template: &str) -> RegionMarks {
    marks_in(&[
        ("card.wisp", &format!("<style>{style}</style>\n{template}")),
        OTHER,
    ])
}

#[test]
fn a_span_in_a_flex_cell_is_blockified_so_the_cell_is_marked() {
    // When: the span is a flex item, and so a box
    let found = card(
        ".cell { display: flex; }",
        "<div class=\"cell\"><span>a</span></div>",
    );

    // Then
    assert_eq!(
        found.at.iter().copied().collect::<Vec<_>>(),
        vec![(2, 1)],
        "{FIX}"
    );
}

#[test]
fn a_span_in_a_block_is_inline_so_no_mark_is_made() {
    // When
    let found = card(
        ".cell { display: block; }",
        "<div class=\"cell\"><span>a</span></div>",
    );

    // Then
    assert!(found.at.is_empty(), "{FIX}");
    assert_eq!(
        (
            found.counts.refused,
            found.counts.reasons.iter().copied().collect::<Vec<_>>()
        ),
        (1, vec!["display"]),
        "{FIX}"
    );
}

#[test]
fn only_the_largest_eligible_subtree_is_marked() {
    // When
    let found = card(
        ".a { padding: 1px; }",
        "<div class=\"a\"><div class=\"a\"><div class=\"a\"></div></div></div>",
    );

    // Then
    assert_eq!(
        found.at.iter().copied().collect::<Vec<_>>(),
        vec![(2, 1)],
        "{FIX}"
    );
    assert_eq!(found.counts.marked, 1, "{FIX}");
}

#[test]
fn a_rounded_member_refuses_and_its_plain_parent_below_the_root_is_marked() {
    // When: the root's child holds a rounded grandchild's sibling subtree
    let template = "<div><div class=\"r\"></div><div><div></div></div></div>";
    let found = card(".r { border-radius: 4px; }", template);

    // Then: the root is refused for its rounded child; the plain sibling is marked
    assert_eq!(
        found.at.iter().copied().collect::<Vec<_>>(),
        vec![(2, 27)],
        "{FIX}"
    );
    assert!(
        found.counts.reasons.contains("border-top-left-radius"),
        "{FIX}"
    );
}

#[test]
fn a_rounded_root_is_refused_and_its_child_subtree_is_marked() {
    // When
    let found = card(
        ".r { border-radius: 4px; }",
        "<div class=\"r\"><div><div></div></div></div>",
    );

    // Then
    assert_eq!(
        found.at.iter().copied().collect::<Vec<_>>(),
        vec![(2, 16)],
        "{FIX}"
    );
    assert!(
        found.counts.reasons.contains("border-top-left-radius"),
        "{FIX}"
    );
}

#[test]
fn a_clipping_root_is_refused_and_its_child_subtree_is_marked() {
    // When
    let found = card(
        ".clip { overflow: hidden; }",
        "<div class=\"clip\"><div><div></div></div></div>",
    );

    // Then
    assert_eq!(
        found.at.iter().copied().collect::<Vec<_>>(),
        vec![(2, 19)],
        "{FIX}"
    );
    assert!(found.counts.reasons.contains("overflow-x"), "{FIX}");
}

#[test]
fn a_guard_longhand_decided_at_run_time_loses_the_mark_and_is_counted() {
    // Given: a class directive positions the member
    let style = ".m.on { position: relative; }";
    let template =
        "<script>let on = true;</script>\n<div><div class=\"m\" class:on={on}></div></div>";

    // When
    let found = marks_in(&[
        ("card.wisp", &format!("<style>{style}</style>\n{template}")),
        OTHER,
    ]);

    // Then
    assert!(
        found.at.is_empty(),
        "{:?} {:?}; {FIX}",
        found.at,
        found.counts
    );
    let counts = (
        found.counts.lost_to_variable,
        found.counts.reasons.contains("position"),
    );
    assert_eq!(counts, (1, true), "{FIX}");
}

#[test]
fn a_block_component_or_image_under_an_element_refuses_its_mark() {
    for (template, reason) in [
        (
            "<script>let on = true;</script>\n<div><p></p>{if on}<div></div>{/if}</div>",
            "block",
        ),
        ("<div><img src=\"a.png\"></div>", "tag"),
    ] {
        // When
        let found = marks_in(&[("card.wisp", template), OTHER]);

        // Then
        assert!(found.at.is_empty(), "{template}; {FIX}");
        assert!(
            found.counts.reasons.contains(reason),
            "{template}: {:?}; {FIX}",
            found.counts
        );
    }
}

#[test]
fn without_the_crates_other_sheets_no_element_is_judged_or_marked() {
    // When: no other component, so a rule elsewhere could not be seen
    let found = marks_in(&[("card.wisp", "<div><div></div></div>")]);

    // Then
    assert!(found.at.is_empty(), "{FIX}");
    assert_eq!(
        found.counts,
        MarkCounts {
            unjudgeable: 1,
            reasons: ["unjudgeable"].into(),
            ..MarkCounts::default()
        },
        "{FIX}"
    );
}
