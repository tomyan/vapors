//! Where a rounded member is admitted as a centred text: by its
//! declared style (`region_centred.rs`), a direct child of a flex cell
//! whose children are all leaves (`region_select.rs`). Out of that
//! shape a rounded member refuses its cell.

use super::tests::{FIX, card};

/// A flex cell and a badge: a flex item of a definite size, rounded,
/// that centres its text both ways and neither grows nor shrinks.
const BADGE: &str = ".cell { display: flex; } \
    .badge { flex: none; width: 28px; height: 28px; border-radius: 14px; display: flex; \
    align-items: center; justify-content: center; }";

#[test]
fn a_rounded_centred_text_directly_in_a_flex_cell_is_admitted_and_the_cell_marked() {
    // When
    let found = card(
        BADGE,
        "<div class=\"cell\"><div class=\"badge\">a</div><span>b</span></div>",
    );

    // Then
    assert_eq!(
        found.at.iter().copied().collect::<Vec<_>>(),
        vec![(2, 1)],
        "{FIX}"
    );
    assert_eq!(found.counts.refused, 0, "{:?}; {FIX}", found.counts);
}

#[test]
fn a_centred_text_without_the_flex_shorthand_is_admitted() {
    // When: no `flex` declared, so the item may shrink (the run-time
    // form takes any shrink: its text narrower than the box, or refused)
    let found = card(
        ".cell { display: flex; } .badge { width: 28px; height: 28px; border-radius: 14px; \
         display: flex; align-items: center; justify-content: center; }",
        "<div class=\"cell\"><div class=\"badge\">a</div></div>",
    );

    // Then
    assert_eq!(found.counts.marked, 1, "{:?}; {FIX}", found.counts);
}

#[test]
fn a_rounded_member_out_of_the_centred_shape_one_way_refuses_its_cell() {
    // each out of the shape the mark reads; the run-time form
    // (`elements/src/layout/region_row_form.rs` `item_form`, `centres`)
    // refuses each but the em height, which it resolves to pixels
    for out in [
        "width: auto",
        "width: 50%",
        "height: 2em",
        "align-items: flex-start",
        "justify-content: flex-start",
        "justify-content: space-between",
        "flex-direction: column",
        "flex-wrap: wrap",
        "border-top-style: solid",
        "display: block",
        "flex: auto",
        "flex-grow: 1",
        "flex-basis: 10px",
        "margin-left: 4px",
        "padding-left: 4px",
        "min-width: 10px",
        "max-height: 30px",
        "aspect-ratio: 2",
        "align-self: center",
    ] {
        // When
        let found = card(
            &format!("{BADGE} .out {{ {out}; }}"),
            "<div class=\"cell\"><div class=\"badge out\">a</div></div>",
        );

        // Then
        assert!(found.at.is_empty(), "{out}: {:?}; {FIX}", found.at);
        assert!(
            found.counts.reasons.contains("border-top-left-radius"),
            "{out}: {:?}; {FIX}",
            found.counts
        );
    }
}

#[test]
fn a_rounded_centred_text_is_refused_where_its_root_would_be_no_row_of_items() {
    // the cell a block; the badge a grandchild; the badge holding an element
    let cases = [
        (
            ".cell { display: block; }",
            "<div class=\"cell\"><div class=\"badge\">a</div></div>",
        ),
        (
            "",
            "<div class=\"cell\"><div class=\"cell\"><div class=\"badge\">a</div></div><span>b</span></div>",
        ),
        (
            "",
            "<div class=\"cell\"><div class=\"badge\"><span>a</span></div></div>",
        ),
    ];
    for (style, template) in cases {
        // When
        let found = card(&format!("{BADGE} {style}"), template);

        // Then: the outer cell is not marked
        assert!(
            !found.at.contains(&(2, 1)),
            "{template}: {:?}; {FIX}",
            found.at
        );
    }
}

#[test]
fn a_rounded_member_with_an_alignment_left_undeclared_refuses_its_cell() {
    // align-items undeclared stretches; justify-content undeclared starts
    for shape in [
        "display: flex; justify-content: center",
        "display: flex; align-items: center",
    ] {
        // When
        let found = card(
            &format!(
                ".cell {{ display: flex; }} \
                 .badge {{ width: 28px; height: 28px; border-radius: 14px; {shape}; }}"
            ),
            "<div class=\"cell\"><div class=\"badge\">a</div></div>",
        );

        // Then
        assert!(found.at.is_empty(), "{shape}: {:?}; {FIX}", found.at);
    }
}
