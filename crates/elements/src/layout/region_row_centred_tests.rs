//! The row program's centred text item (`region_row_form.rs`
//! `ItemForm::Centred`): a flex item of a definite size, unpadded, whose
//! one text is centred along and across it, as a list row's avatar is.
//! A cell holding such items is answered by the row program and lays
//! out, paints and hits as with regions off. A text wider than its box
//! is left to the nested tree; a rounded item out of the shape keeps
//! its cell's ordinary boxes.

use super::row_pill_tests::overflow_of;
use super::row_tests::{FIX, VIEWPORT, cell, counts_as_off, page};

#[test]
fn a_cell_of_centred_texts_is_answered_by_the_row_program_and_lays_out_as_with_regions_off() {
    // each cell form: sized by its items, two items with a gap, at the
    // top, stretched
    for class in ["number", "pair", "pair top", "pair stretch"] {
        // Given / When: the page, then narrower
        let (counts, records) = counts_as_off(2, &[600.0, 340.0], |doc, row, at| {
            cell(doc, row, class, "badge", &[&format!("A{at}"), "Bc"]);
        });

        // Then
        assert_eq!(records, 2, "{class}: every cell stands as a region; {FIX}");
        assert_eq!(
            (counts.programs, counts.left_form, counts.left_ask),
            (counts.evaluations, 0, 0),
            "{class}: every ask is the row program's: {counts:?}; {FIX}"
        );
    }
}

#[test]
fn a_square_centred_text_is_answered_by_the_row_program_too() {
    // Given / When
    let (counts, records) = counts_as_off(2, &[600.0], |doc, row, at| {
        cell(doc, row, "pair", "badge square", &[&format!("A{at}"), "Bc"]);
    });

    // Then
    assert_eq!(records, 2, "{FIX}");
    assert_eq!(
        (counts.programs, counts.left_form),
        (counts.evaluations, 0),
        "{counts:?}; {FIX}"
    );
}

#[test]
fn a_text_taller_than_its_box_is_centred_above_it_as_with_regions_off() {
    // a 40 px font in a 28 px box, so the text's inset across the box
    // is negative: in a cell that centres its items, and in one that
    // starts them, where the text rises above the cell
    for class in ["pair", "pair top"] {
        // Given / When
        let (counts, records) = counts_as_off(2, &[600.0, 340.0], |doc, row, at| {
            cell(doc, row, class, "badge tall", &[&format!("{at}"), "I"]);
        });

        // Then
        assert_eq!(records, 2, "{class}; {FIX}");
        assert_eq!(
            (counts.programs, counts.left_form),
            (counts.evaluations, 0),
            "{class}: {counts:?}; {FIX}"
        );
    }
}

#[test]
fn a_text_taller_than_its_box_gives_its_cell_the_overflow_of_ordinary_boxes() {
    // Given / When: the tall text in a cell that starts its items, so
    // the text starts above the box and the cell
    let [off, on] = [true, false].map(|regions_off| {
        let cells = std::cell::RefCell::new(Vec::new());
        let mut doc = page(1, |doc, row, at| {
            let cell = cell(doc, row, "pair top", "badge tall", &[&format!("{at}")]);
            cells.borrow_mut().push(cell);
        });
        doc.boxes.regions_off = regions_off;
        doc.update(VIEWPORT).expect("updates");
        let cell = cells.borrow()[0];
        (doc.boxes.region_counts.programs, overflow_of(&doc, cell))
    });

    // Then: the program answered, and the cell's overflow starts where
    // the text does, above the cell, as Taffy's
    assert!(on.0 > 0, "no program answer; {FIX}");
    assert!(
        off.1.top < 0.0,
        "the text rises above the cell: {:?}; {FIX}",
        off.1
    );
    assert_eq!(on.1, off.1, "{FIX}");
}

#[test]
fn a_text_wider_than_its_box_is_left_to_the_nested_tree_and_lays_out_as_with_regions_off() {
    // a text that wraps in its box, and one with no break that overflows it
    for text in ["Wider than it", "Wwwwwwwwwwww"] {
        // Given / When
        let (counts, records) = counts_as_off(2, &[600.0, 340.0], |doc, row, at| {
            cell(doc, row, "pair", "badge", &[&format!("A{at}"), text]);
        });

        // Then: no ask of these cells is the program's
        assert_eq!(records, 2, "{text}; {FIX}");
        assert_eq!(counts.programs, 0, "{text}: {counts:?}; {FIX}");
    }
}

#[test]
fn a_rounded_item_that_starts_its_text_keeps_its_cells_ordinary_boxes() {
    // Given / When: a definite size, its text at the main start: no pill
    // (a width) and no centred text
    let (_, records) = counts_as_off(2, &[600.0], |doc, row, at| {
        cell(doc, row, "pair", "badge start", &[&format!("A{at}"), "Bc"]);
    });

    // Then: the guard refuses the rounded member
    assert_eq!(records, 0, "{FIX}");
}

#[test]
fn a_centred_text_member_is_hit_and_named_to_accessibility_as_with_regions_off() {
    // Given: a cell of one badge, 28 px square from 24 px, centred
    // across its 51 px cell, with regions off and on
    let docs = [true, false].map(|regions_off| {
        let mut doc = page(2, |doc, row, at| {
            cell(doc, row, "number", "badge", &[&format!("A{at}")]);
        });
        doc.boxes.regions_off = regions_off;
        doc.update(VIEWPORT).expect("updates");
        doc
    });

    // When: the pointer over the first badge's middle
    let seen = docs.each_ref().map(|doc| {
        let body = doc.body();
        let badge = doc.children(doc.children(doc.children(body)[0])[0])[0];
        let painted = doc.painted().expect("painted");
        let at = [38.0, 25.5];
        (
            painted.hit(at) == Some(badge),
            painted.cursor(at),
            doc.ax_mirror_snapshot().expect("a snapshot"),
        )
    });

    // Then: a click or hover there reaches the badge, and the
    // accessibility tree is the one without regions
    assert!(seen[0].0, "regions off: the badge is hit; {FIX}");
    assert_eq!(
        docs[1].boxes.regions.records().count(),
        2,
        "the cells stand as regions; {FIX}"
    );
    assert!(
        seen[1] == seen[0],
        "regions on: the hit, cursor and accessibility nodes as off; {FIX}"
    );
}

#[test]
fn a_fixed_text_box_in_another_items_shape_is_left_to_the_nested_tree() {
    // an unpadded square pill, in the pill's shape, as a plain box and
    // as a fixed-text site (`fixed_text.rs`)
    let programs = [false, true].map(|fixed| {
        // Given / When
        let (counts, records) = counts_as_off(2, &[600.0], |doc, row, at| {
            let cell = cell(doc, row, "number", "pill bare square", &[&format!("A{at}")]);
            let item = doc.children(cell)[0];
            let element = doc.arena.get_mut(item, "a fixed-text site").element_mut();
            element.expect("an element").fixed_text_site = fixed;
        });
        assert_eq!(
            records, 2,
            "fixed text {fixed}: every cell stands as a region; {FIX}"
        );
        (counts.programs, counts.evaluations)
    });

    // Then: the plain pill's cell is the row program's; the fixed-text
    // one takes no form but the centred text, so no ask of it is
    let [(plain, asks), (fixed, _)] = programs;
    assert_eq!(
        plain, asks,
        "the plain pill's cell is answered by the row program; {FIX}"
    );
    assert_eq!(fixed, 0, "a fixed-text box is no pill: {programs:?}; {FIX}");
}
