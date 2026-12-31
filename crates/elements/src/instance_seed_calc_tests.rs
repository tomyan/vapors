//! Rows whose members hold a `calc()` with a % term, written to and
//! removed: such rows never mount compact (`style_member`), so nothing
//! is seeded and each lays out as with selection off.

use vapors_dom::{Dom, NodeId};

use super::page::{
    FIX, Outcome, ROWS, document, members, mount_detached, outcome, page, seeded, viewport,
};
use crate::document::Document;

type RowsWrite = fn(&mut Document, &[Vec<NodeId>]);

/// What a page of `rows` rows whose cells are sized by a percentage calc
/// shows after its first update, `write` (given each row's root and
/// members) and a second update, selection on and off; with the rows
/// seeded and compact after it, selection on.
fn calc_rows_written(rows: usize, write: RowsWrite) -> (Outcome, Outcome, (usize, usize)) {
    let css = ".cell { width: calc(20% + 4px); }";
    let [ours, theirs] = [true, false].map(|selected| {
        let mut doc = document(css, selected);
        let body = doc.body();
        let roots: Vec<_> = (0..rows)
            .map(|row| {
                let root = mount_detached(&mut doc, &format!("row {row}"));
                doc.append(body, root);
                root
            })
            .collect();
        doc.update(viewport()).expect("the first update");
        let named: Vec<Vec<_>> = roots
            .iter()
            .map(|&root| [vec![root], members(&doc, root)].concat())
            .collect();
        write(&mut doc, &named);
        let shown = outcome(&mut doc);
        (shown, (seeded(&doc), doc.compact_counts().live))
    });
    (ours.0, theirs.0, ours.1)
}

#[test]
fn a_row_with_a_percentage_calc_member_written_to_is_not_seeded() {
    // Given: one row, its cells sized by a calc with a % term
    // When: a text written into its first cell
    let (ours, theirs, seeded_and_live) = calc_rows_written(1, |doc, named| {
        doc.set_text(named[0][2], "a much longer name");
    });

    // Then: (not the elements restyled: the refused row's round restyles
    // its members)
    assert_eq!(
        seeded_and_live,
        (0, 0),
        "never compact, so not seeded\n{FIX}"
    );
    assert_eq!((ours.0, ours.1), (theirs.0, theirs.1), "{FIX}");
}

#[test]
fn a_compact_row_that_gains_a_percentage_calc_member_is_made_ordinary_at_its_next_update() {
    let css = ".row[data-wide] .cell { width: calc(50% - 2px); }";
    let [ours, theirs] = [true, false].map(|selected| {
        // Given: rows updated, compact with selection on
        let (mut doc, roots) = page(css, selected);
        doc.update(viewport()).expect("the first update");
        let live = doc.compact_counts().live;

        // When: the first row's root takes the attribute the calc rule
        // reads
        doc.set_attribute(roots[0], "data-wide", "");
        let shown = outcome(&mut doc);
        let counts = doc.compact_counts();
        (shown, (live, counts.live, counts.invalidated))
    });

    // Then: that row made ordinary by the update's restyle, counted
    // invalidated, laid out as with selection off
    assert_eq!(ours.1, (ROWS, ROWS - 1, 1), "{FIX}");
    assert_eq!((ours.0.0, ours.0.1), (theirs.0.0, theirs.0.1), "{FIX}");
}

#[cfg(feature = "e712-node-free")]
#[test]
fn in_the_proof_mode_a_row_whose_member_holds_a_percentage_calc_is_refused_naming_the_calc() {
    // Given: the proof mode, and a row whose cells use a % calc
    let mut doc = document(".cell { width: calc(20% + 4px); }", false);
    doc.set_node_free_proof(true);
    let body = doc.body();
    let root = mount_detached(&mut doc, "row");
    doc.append(body, root);

    // When
    let errors = doc.update(viewport()).err().map(|e| format!("{e:?}"));

    // Then: refused before layout meets the calc, naming it
    let named = errors
        .as_deref()
        .is_some_and(|e| e.contains("Refused(\"a member's style holds a calc() with a % term"));
    assert!(named, "{errors:?}\n{FIX}");
}
