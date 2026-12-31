//! Rows whose members hold a `calc()` with a % term, written to and
//! removed: such rows never mount compact (`style_member`), so nothing
//! is seeded and each lays out as with selection off.

use vapors_dom::{Dom, NodeId};

use super::page::{FIX, Outcome, document, members, mount_detached, outcome, seeded};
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
        doc.update(super::page::viewport())
            .expect("the first update");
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
