//! What the row bound refuses, each with its reason.

use super::*;

#[test]
fn a_subtree_outside_the_form_is_refused_with_its_reason() {
    let cases: [(&str, &str); 9] = [
        (
            ".x { overflow: hidden; }",
            "a clip or scroll container below the row",
        ),
        (
            ".x { overflow-y: auto; height: 10px; }",
            "a clip or scroll container below the row",
        ),
        (".x { outline: 2px solid #000; }", "an outline or a shadow"),
        (
            ".x { box-shadow: 0 4px 8px #000; }",
            "an outline or a shadow",
        ),
        (
            ".x { display: flex; flex-direction: column; }",
            "a column or wrapping flex container",
        ),
        (
            ".x { display: flex; flex-wrap: wrap; }",
            "a column or wrapping flex container",
        ),
        (
            ".x { margin-top: -4px; }",
            "a margin that is auto, negative or not pixels",
        ),
        (".x { height: 50%; }", "a height that is not pixels"),
        (
            ".x { position: relative; top: 3px; }",
            "a relative box moved by an inset",
        ),
    ];
    for (css, reason) in cases {
        // Given
        let css = format!(".r {{ position: relative; height: 40px; }} {css}");
        let (doc, rows) = page(&css, 1.0, &[El("r", vec![El("x", vec![Tx("text")])])]);

        // When
        let bound = doc.row_bound(rows[0]);

        // Then
        assert_eq!(bound, Err(reason), "{css}; {FIX}");
    }
}

#[test]
fn a_row_holding_an_element_another_reader_finds_by_its_box_is_refused() {
    let cases = [
        ("role", "button", "an element with an accessibility role"),
        ("tabindex", "0", "an element that can take focus"),
    ];
    for (name, value, reason) in cases {
        // Given: a row the bound answers
        let css = ".r { position: relative; height: 40px; }";
        let (mut doc, rows) = page(css, 1.0, &[El("r", vec![El("x", vec![Tx("text")])])]);
        assert!(doc.row_bound(rows[0]).is_ok(), "{FIX}");

        // When
        let cell = doc.children(rows[0])[0];
        doc.set_attribute(cell, name, value);
        doc.update(viewport(1.0)).expect("updates");

        // Then
        assert_eq!(doc.row_bound(rows[0]), Err(reason), "{name}; {FIX}");
    }
}

#[test]
fn a_row_that_scrolls_or_pads_its_side_by_a_share_is_refused() {
    let cases = [
        ("overflow-x: auto", Some("a row that scrolls")),
        ("overflow-y: scroll", Some("a row that scrolls")),
        ("overflow: hidden", None),
        (
            "padding-left: 10%",
            Some("a border or padding that is not pixels"),
        ),
        ("padding-right: 6px", None),
    ];
    for (overflow, reason) in cases {
        // Given
        let css = format!(".r {{ position: relative; height: 40px; {overflow}; }}");
        let (doc, rows) = page(&css, 1.0, &[El("r", vec![El("x", vec![Tx("text")])])]);

        // When
        let bound = doc.row_bound(rows[0]);

        // Then: a scroll container's range is read from its child boxes,
        // and a share is of the list's width
        assert_eq!(bound.err(), reason, "{overflow}; {FIX}");
    }
}
