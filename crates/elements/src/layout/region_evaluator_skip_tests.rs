//! A layout makes a region evaluator only when a region root is asked or
//! this update's box build admitted one (leads E677, E680): none on a
//! page where no region stands, and none for an update that asks no
//! standing root.

use vapors_dom::Dom;

use super::marks_walk_tests::{changed, pages, retext};
use super::selection_tests::{FIX, standing, update};
use crate::layout::region::build::production_selection;
use crate::layout::region::nested::NestedCounts;
use crate::layout::region::parity::assert_as_off;

#[test]
fn an_update_of_a_page_where_no_region_stands_makes_no_evaluator() {
    // Given: hinted roots, none a row
    let _production = production_selection();
    let mut pages = pages(&[("card", "line"), ("row padded", "label")]);

    // When: an update with no change, then one with a text changed
    update(&mut pages[1].0);
    changed(&mut pages, |doc, roots| {
        retext(doc, roots[0], "a line, changed");
    });

    // Then
    let [(off, _), (on, _)] = &pages;
    assert_eq!(on.boxes.region_evaluators, 0, "{FIX}");
    assert_eq!(on.boxes.region_counts.evaluations, 0, "{FIX}");
    assert_as_off(off, on, FIX);
}

#[test]
fn an_update_that_admits_the_first_region_makes_an_evaluator() {
    // Given: no region stands
    let _production = production_selection();
    let mut pages = pages(&[("card", "line"), ("row padded", "label")]);

    // When: the padded row loses its padding
    changed(&mut pages, |doc, roots| {
        doc.set_attribute(roots[1], "class", "row");
    });

    // Then
    let [(off, _), (on, roots)] = &pages;
    assert_eq!(on.boxes.region_evaluators, 1, "{FIX}");
    assert_eq!(standing(on), [roots[1]], "{FIX}");
    assert_as_off(off, on, FIX);
}

#[test]
fn an_update_with_no_change_makes_no_evaluator_though_a_region_stands() {
    // Given: a row standing
    let _production = production_selection();
    let mut pages = pages(&[("card", "line"), ("row", "label")]);
    let before = pages[1].0.boxes.region_evaluators;

    // When: two updates with no change
    changed(&mut pages, |_, _| {});
    changed(&mut pages, |_, _| {});

    // Then: no root was asked, so none was made; the row stands with its
    // shape, and the update reports no region work
    let [(off, _), (on, roots)] = &pages;
    assert_eq!(on.boxes.region_evaluators, before, "{FIX}");
    assert_eq!(standing(on), [roots[1]], "{FIX}");
    assert_eq!(on.boxes.region_rows.len(), 1, "{FIX}");
    assert_eq!(on.boxes.region_counts, NestedCounts::default(), "{FIX}");
    assert_as_off(off, on, FIX);
}

#[test]
fn edits_after_updates_with_no_change_are_laid_out_by_an_evaluator_made_then() {
    // Given: a row standing, then an update with no change
    let _production = production_selection();
    let mut pages = pages(&[("card", "line"), ("row", "label")]);
    changed(&mut pages, |_, _| {});
    let before = pages[1].0.boxes.region_evaluators;

    // When / Then: a text under the row changes: its root is built
    // again, so the evaluator is made and sizes its items anew
    changed(&mut pages, |doc, roots| retext(doc, roots[1], "changed"));
    let [(off, _), (on, roots)] = &pages;
    assert_eq!(on.boxes.region_evaluators, before + 1, "{FIX}");
    assert_eq!(on.boxes.region_counts.row_items_sized, 2, "{FIX}");
    assert_eq!(standing(on), [roots[1]], "{FIX}");
    assert_as_off(off, on, FIX);

    // When / Then: a text outside any region changes: no root is asked
    changed(&mut pages, |doc, roots| {
        retext(doc, roots[0], "a line, changed");
    });
    let [(off, _), (on, roots)] = &pages;
    assert_eq!(on.boxes.region_evaluators, before + 1, "{FIX}");
    assert_eq!(standing(on), [roots[1]], "{FIX}");
    assert_as_off(off, on, FIX);

    // When / Then: the row is removed: its record and shape go, counted,
    // with no evaluator made
    changed(&mut pages, |doc, roots| {
        let row = roots.pop().expect("the row");
        doc.remove(row);
    });
    let [(off, _), (on, _)] = &pages;
    assert_eq!(on.boxes.region_evaluators, before + 1, "{FIX}");
    assert_eq!(on.boxes.region_counts.members_forgotten, 4, "{FIX}");
    assert_eq!(
        (standing(on).len(), on.boxes.region_rows.len()),
        (0, 0),
        "{FIX}"
    );
    assert_as_off(off, on, FIX);

    // and an update with no change after it reports none of that work
    changed(&mut pages, |_, _| {});
    let on = &pages[1].0;
    assert_eq!(
        on.boxes.region_counts,
        crate::layout::region::nested::NestedCounts::default(),
        "the last update's counts were left standing; {FIX}"
    );
}

#[test]
fn the_last_region_removed_leaves_counts_of_no_evaluation() {
    // Given: a row standing, evaluated at the first update
    let _production = production_selection();
    let mut pages = pages(&[("card", "line"), ("row", "label")]);
    assert!(pages[1].0.boxes.region_counts.evaluations > 0, "{FIX}");

    // When: it is removed, then a text changes
    changed(&mut pages, |doc, roots| {
        let row = roots.pop().expect("the row");
        doc.remove(row);
    });
    let made = pages[1].0.boxes.region_evaluators;
    changed(&mut pages, |doc, roots| retext(doc, roots[0], "changed"));

    // Then: the later update made no evaluator and reports no region work
    let [(off, _), (on, _)] = &pages;
    assert_eq!(on.boxes.region_evaluators, made, "{FIX}");
    assert_eq!(on.boxes.region_counts.evaluations, 0, "{FIX}");
    assert_as_off(off, on, FIX);
}
