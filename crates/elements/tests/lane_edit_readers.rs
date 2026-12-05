//! A row removed from a list whose rows read the list's height
//! (docs/plans/aside-fill-below-children.md). The list's box is built
//! again with its lane kept, and what its parent asked it is asked
//! again, its height first, with no height base where the lane was
//! written with one. No row changed, so that query is answered aside:
//! every row is laid out with no height base, and each row that reads
//! one is left, below itself, as for the query. The list's layout then
//! finds its lane unchanged. The lane now takes its rows' height bases
//! for unknown after such a query, so the layout lays out again the
//! rows that read them, and no other row.
#![allow(clippy::float_cmp)] // whole pixels, compared exactly

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{Dom, NodeId};
use vapors_elements::{Document, UpdateCounts};

use crate::support;
use support::basics::{document, element, viewport};
use support::column_list_page::column_list;
use support::oracle::assert_matches_full;

/// A flex column whose list is 100 px high; a row of class `reads` is
/// at least half of it. Every row is a column of two parts, the second
/// taking the height the first leaves.
const PAGE: &str = "body { margin: 0; display: flex; flex-direction: column; height: 200px; } \
    .list { height: 100px; flex-shrink: 0; } \
    .row { display: flex; flex-direction: column; min-height: 20px; } \
    .reads { min-height: 50%; } \
    .part { flex: none; height: 10px; } \
    .part:last-child { flex: 1 1 0px; }";

struct Page {
    doc: Rc<RefCell<Document>>,
    rows: Vec<NodeId>,
    /// Each row's second part.
    seconds: Vec<NodeId>,
}

/// 30 rows under [`PAGE`], each of class `reads` when `reads(index)`,
/// updated once at 400 by 300.
fn rows(reads: impl Fn(usize) -> bool) -> Page {
    let mut doc = document();
    let body = doc.body();
    let list = element(&mut doc, body, "div", "list");
    let (mut rows, mut seconds) = (Vec::new(), Vec::new());
    for index in 0..30 {
        let class = if reads(index) { "row reads" } else { "row" };
        let row = element(&mut doc, list, "div", class);
        element(&mut doc, row, "div", "part");
        seconds.push(element(&mut doc, row, "div", "part"));
        rows.push(row);
    }
    doc.add_stylesheet("app.css", PAGE).expect("parses");
    doc.update(viewport(400.0, 300.0)).expect("updates");
    Page {
        doc: Rc::new(RefCell::new(doc)),
        rows,
        seconds,
    }
}

impl Page {
    fn height(&self, node: NodeId) -> f32 {
        let doc = self.doc.borrow();
        let painted = doc.painted().expect("updated");
        painted.border_box(node).expect("laid out").height
    }

    /// Takes the last row but one out of the document and updates.
    fn remove_one(&self) -> UpdateCounts {
        let mut doc = self.doc.borrow_mut();
        doc.remove(self.rows[28]);
        doc.update(viewport(400.0, 300.0)).expect("updates");
        doc.update_counts()
    }

    fn assert_fresh(&self, step: &str) {
        assert_matches_full(&self.doc, viewport(400.0, 300.0), step);
    }
}

#[test]
fn a_row_removed_leaves_the_rows_that_read_the_lists_height_as_a_fresh_update_has_them() {
    // Given: every row at least half the list, its second part 40 px
    let page = rows(|_| true);
    assert_eq!(
        page.height(page.seconds[0]),
        40.0,
        "50 px less the first part"
    );

    // When
    page.remove_one();

    // Then
    assert_eq!(page.height(page.seconds[0]), 40.0);
    assert_eq!(page.height(page.seconds[29]), 40.0);
    page.assert_fresh("a row removed, every row reads the height");
}

#[test]
fn only_the_rows_that_read_the_lists_height_are_laid_out_again() {
    // Given, When: no row reads the height; then 3 of the 29 left do
    let none = rows(|_| false).remove_one();
    let three = rows(|index| index % 10 == 0);
    let some = three.remove_one();

    // Then: 3 rows more, each asked by the list once more, its own
    // lane asking its first part before it declines at the growing
    // second: 2 asks a reader. Each reader is then laid out by Taffy,
    // which counts 8 boxes laid out for it: the row, and its two parts
    // asked their sizes and their layouts at the row's new height, each
    // a miss (observed; I derived 3, counting one layout a box, and
    // have not derived the 7 for the parts ask by ask).
    assert_eq!(some.lane_children_asked - none.lane_children_asked, 3 * 2);
    assert_eq!(some.boxes_laid_out - none.boxes_laid_out, 3 * 8);
    assert_eq!(three.height(three.seconds[0]), 40.0);
    assert_eq!(three.height(three.seconds[1]), 10.0);
    three.assert_fresh("a row removed, three rows read the height");
}

/// A list 100 px high of 40 plain rows of 20 px
/// (`column_list_page.rs`).
const DEFINITE: &str = ".list { height: 100px; flex: none; } .gone { display: none; }";

#[test]
fn an_edit_of_plain_rows_asks_what_it_asked_before() {
    // Given, When: one edit and one update each, on pages of 40 rows
    let removed = {
        let page = column_list(40, DEFINITE, 400.0);
        page.doc.borrow_mut().remove(page.rows[38]);
        let counts = page.update_at(400.0);
        page.assert_fresh_at(400.0, "a row removed");
        counts
    };
    let hidden = {
        let page = column_list(40, DEFINITE, 400.0);
        page.set_class(page.rows[38], "row gone");
        let counts = page.update_at(400.0);
        page.assert_fresh_at(400.0, "a row hidden");
        counts
    };
    let unedited = column_list(40, DEFINITE, 400.0).update_at(400.0);

    // Then: the lane's asks of each, as before this change. Removed:
    // the height query answered aside asks the 39 rows left, the layout
    // none (no row reads the height), the column the list. Hidden: the
    // list is built whole, so every row is asked for the query and for
    // the layout, and the list by the column.
    let asked = |counts: &UpdateCounts| counts.lane_children_asked;
    assert_eq!(
        [asked(&unedited), asked(&removed), asked(&hidden)],
        [0, 39 + 1, 39 + 39 + 1]
    );
}
