//! Where a rounded member is admitted: a pill by its declared style
//! (`region_pill.rs`) that is a direct child of a flex cell whose
//! children are all leaves (`region_select.rs`). Any other rounded
//! member refuses its cell, as before pills were admitted.

use super::tests::{FIX, card};

/// A flex cell and a pill: a flex item of a definite height, rounded,
/// that centres its text across it.
const PILL: &str = ".cell { display: flex; } \
    .pill { display: flex; align-items: center; height: 22px; padding: 0 10px; border-radius: 11px; }";

#[test]
fn a_rounded_pill_directly_in_a_flex_cell_is_admitted_and_the_cell_marked() {
    // When
    let found = card(
        PILL,
        "<div class=\"cell\"><div class=\"pill\">a</div><span>b</span></div>",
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
fn a_rounded_member_out_of_the_pill_shape_one_way_refuses_its_cell_as_before() {
    // a width, its text at the top, justified, a column, wrapping, an
    // auto or percentage height, a border, a block, growing, a margin,
    // a limit, a ratio, a basis, its own alignment, a percentage
    // padding, a declared start: each refused by the run-time form
    // (`elements/src/layout/region_row_form.rs` `item_form`, `pill`)
    for out in [
        "width: 28px",
        "align-items: flex-start",
        "justify-content: center",
        "flex-direction: column",
        "flex-wrap: wrap",
        "height: auto",
        "height: 50%",
        "border-top-style: solid",
        "display: block",
        "flex-grow: 1",
        "margin-left: 4px",
        "min-width: 10px",
        "max-height: 30px",
        "aspect-ratio: 2",
        "flex-basis: 10px",
        "align-self: center",
        "padding-left: 5%",
        "justify-content: flex-start",
    ] {
        // When
        let found = card(
            &format!("{PILL} .out {{ {out}; }}"),
            "<div class=\"cell\"><div class=\"pill out\">a</div></div>",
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
fn a_rounded_pill_is_refused_where_its_root_would_be_no_row_of_items() {
    // the cell a block; the pill a grandchild; the pill holding an
    // element; a sibling holding an element
    let cases = [
        (
            ".cell { display: block; }",
            "<div class=\"cell\"><div class=\"pill\">a</div></div>",
        ),
        (
            "",
            "<div class=\"cell\"><div class=\"cell\"><div class=\"pill\">a</div></div><span>b</span></div>",
        ),
        (
            "",
            "<div class=\"cell\"><div class=\"pill\"><span>a</span></div></div>",
        ),
        (
            "",
            "<div class=\"cell\"><div class=\"pill\">a</div><div><span>b</span></div></div>",
        ),
    ];
    for (style, template) in cases {
        // When
        let found = card(&format!("{PILL} {style}"), template);

        // Then: the outer cell is not marked
        assert!(
            !found.at.contains(&(2, 1)),
            "{template}: {:?}; {FIX}",
            found.at
        );
    }
}

#[test]
fn a_pill_whose_one_padding_declaration_holds_another_unit_refuses_its_cell() {
    // one shorthand sets every side, so each of its values must be a
    // length in pixels or a zero: narrower than the run-time form,
    // which takes any padding that resolves to a length (`em`)
    for padding in ["0 5%", "0 1em", "0 calc(1px + 1%)"] {
        // When
        let style = format!(
            ".cell {{ display: flex; }} .pill {{ display: flex; align-items: center; \
             height: 22px; padding: {padding}; border-radius: 11px; }}"
        );
        let found = card(
            &style,
            "<div class=\"cell\"><div class=\"pill\">a</div></div>",
        );

        // Then
        assert!(found.at.is_empty(), "{padding}: {:?}; {FIX}", found.at);
    }
}
