//! The row program's pill item (`region_row_form.rs` `ItemForm::Pill`):
//! a flex item of a definite height with plain padding whose one text is
//! centred across it, as a list row's status pill is. A cell holding
//! such items is answered by the row program and lays out, paints and
//! hits as with regions off. A pill out of that shape in any one way is
//! left to the nested tree when its corners are square, as before; with
//! rounded corners its cell keeps ordinary boxes, as before too.

use vapors_dom::Dom;

use super::parity::assert_as_off;
use super::row_tests::{FIX, VIEWPORT, cell, counts_as_off, page};
use crate::document::Document;

#[test]
fn a_cell_of_one_pill_is_answered_by_the_row_program_and_lays_out_as_with_regions_off() {
    // Given / When: the cell sized by its pill, then the page narrower
    let (counts, records) = counts_as_off(4, &[600.0, 340.0], |doc, row, at| {
        cell(doc, row, "number", "pill", &[&format!("Shipped {at}")]);
    });

    // Then
    assert_eq!(records, 4, "every cell stands as a region; {FIX}");
    assert_eq!(
        (counts.programs, counts.left_form, counts.left_ask),
        (counts.evaluations, 0, 0),
        "every ask of a pill's cell is the row program's: {counts:?}; {FIX}"
    );
}

#[test]
fn pills_in_the_shape_with_other_padding_sizing_and_text_height_are_the_programs() {
    // vertical padding in a border-box and a content-box height; a text
    // taller than the pill; two pills with a gap; each
    // cross alignment of the cell
    let cases: [(&str, &str); 7] = [
        ("number", "pill vpad"),
        ("number", "pill vpad content"),
        ("number", "pill short"),
        ("number", "pill big"),
        ("pair", "pill"),
        ("pair top", "pill vpad"),
        ("pair stretch", "pill"),
    ];
    for (class, item) in cases {
        // Given / When
        let (counts, records) = counts_as_off(2, &[600.0], |doc, row, at| {
            cell(doc, row, class, item, &[&format!("Late {at}"), "x"]);
        });

        // Then
        assert_eq!(records, 2, "{class}, {item}; {FIX}");
        assert_eq!(
            (counts.programs, counts.left_form, counts.left_ask),
            (counts.evaluations, 0, 0),
            "{class}, {item}: {counts:?}; {FIX}"
        );
    }
}

/// The ways out of the pill's shape: its text at the top, at the end, a
/// border, an auto height, wrapping.
const OUT: [&str; 5] = ["starts", "ends", "bordered", "auto", "wraps"];

#[test]
fn a_square_pill_out_of_the_shape_one_way_is_left_to_the_nested_tree() {
    for out in OUT {
        // Given / When
        let item = format!("pill square {out}");
        let (counts, records) = counts_as_off(2, &[600.0], |doc, row, at| {
            cell(doc, row, "number", &item, &[&format!("Late {at}")]);
        });

        // Then: a region as before rounded members were admitted
        assert_eq!(records, 2, "{item}; {FIX}");
        assert_eq!(counts.programs, 0, "{item}: {counts:?}; {FIX}");
        assert!(counts.left_form >= 2, "{item}: {counts:?}; {FIX}");
    }
}

#[test]
fn a_rounded_pill_out_of_the_shape_one_way_keeps_its_cell_on_ordinary_boxes() {
    for out in OUT {
        // Given / When
        let item = format!("pill {out}");
        let (counts, records) = counts_as_off(2, &[600.0], |doc, row, at| {
            cell(doc, row, "number", &item, &[&format!("Late {at}")]);
        });

        // Then: no region, as before rounded members were admitted
        assert_eq!(records, 0, "{item}; {FIX}");
        assert_eq!(counts.evaluations, 0, "{item}: {counts:?}; {FIX}");
    }
}

#[test]
fn a_cell_narrower_than_its_pill_is_left_to_the_nested_tree() {
    // Given / When: an 8 px cell, whose pill Taffy shrinks
    let (counts, records) = counts_as_off(2, &[600.0], |doc, row, at| {
        cell(
            doc,
            row,
            "tight",
            "pill",
            &[&format!("Awaiting payment {at}")],
        );
    });

    // Then
    assert_eq!(records, 2, "{FIX}");
    assert!(counts.left_ask >= 2, "{counts:?}; {FIX}");
    assert_eq!(counts.left_form, 0, "{counts:?}; {FIX}");
}

/// The page of two rows of one pill, regions off and on, updated; each
/// first pill.
fn pill_pages() -> [(Document, vapors_dom::NodeId); 2] {
    [true, false].map(|regions_off| {
        let pills = std::cell::RefCell::new(Vec::new());
        let mut doc = page(2, |doc, row, at| {
            let cell = cell(doc, row, "number", "pill", &[&format!("Late {at}")]);
            pills.borrow_mut().push(doc.children(cell)[0]);
        });
        doc.boxes.regions_off = regions_off;
        doc.update(VIEWPORT).expect("updates");
        (doc, pills.borrow()[0])
    })
}

/// A change made to a page's pill.
type Edit = fn(&mut Document, vapors_dom::NodeId);

#[test]
fn a_pills_text_and_font_changes_are_answered_by_the_program_as_with_regions_off() {
    // Given
    let mut pages = pill_pages();
    let edits: [(&str, Edit); 3] = [
        ("a longer text", |doc, pill| {
            let text = doc.children(pill)[0];
            doc.set_text(text, "Awaiting payment");
        }),
        ("a larger font", |doc, pill| {
            doc.set_attribute(pill, "class", "pill big");
        }),
        ("out of the shape", |doc, pill| {
            doc.set_attribute(pill, "class", "pill square big starts");
        }),
    ];

    for (case, edit) in edits {
        // When
        for (doc, pill) in &mut pages {
            edit(doc, *pill);
            doc.update(VIEWPORT).expect("updates");
        }

        // Then
        let [(off, _), (on, _)] = &pages;
        assert_as_off(off, on, &format!("{case}; {FIX}"));
        let counts = on.boxes.region_counts;
        let programs = case != "out of the shape";
        assert_eq!(counts.programs > 0, programs, "{case}: {counts:?}; {FIX}");
        assert_eq!(counts.left_form > 0, !programs, "{case}: {counts:?}; {FIX}");
    }
}

/// The scrollable overflow of `node`'s box as laid out.
pub(super) fn overflow_of(doc: &Document, node: vapors_dom::NodeId) -> taffy::Rect<f32> {
    let placed = &doc.boxes.placed;
    let slot = placed.slots.of(crate::layout::Key::Element(node));
    placed.boxes[slot.expect("a box")]
        .layout
        .scrollable_overflow_rect
}

#[test]
fn a_pill_shorter_than_its_text_gives_its_cell_the_overflow_of_ordinary_boxes() {
    // Given / When: a pill 10 px high whose text's line is taller, in a
    // cell 8 px high, so the text starts above the pill and the cell
    let [off, on] = [true, false].map(|regions_off| {
        let cells = std::cell::RefCell::new(Vec::new());
        let mut doc = page(1, |doc, row, at| {
            let cell = cell(
                doc,
                row,
                "number low",
                "pill short",
                &[&format!("Late {at}")],
            );
            cells.borrow_mut().push(cell);
        });
        doc.boxes.regions_off = regions_off;
        doc.update(VIEWPORT).expect("updates");
        let cell = cells.borrow()[0];
        (doc.boxes.region_counts.programs, overflow_of(&doc, cell))
    });

    // Then: the program answered, and the cell's overflow starts where
    // the text does, as Taffy's
    assert!(on.0 > 0, "no program answer; {FIX}");
    assert_eq!(on.1, off.1, "{FIX}");
}
