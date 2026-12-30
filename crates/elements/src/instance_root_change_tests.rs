//! A root-only change at a later update refuses an admitted compact row
//! in that update's style pass (T6c): the verdict reads the root's used
//! style too, so it is skipped only when neither the members' nor the
//! root's used styles changed.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{Dom, NodeId};

use crate::document::Document;

use super::selected_page::{FIX, ROWS, page, viewport};

/// The page of `css` updated once with every row admitted, shared for
/// the pointer, and its roots.
fn admitted(css: &str, case: &str) -> (Rc<RefCell<Document>>, Vec<NodeId>) {
    let (mut doc, roots) = page(css, true);
    doc.update(viewport()).expect("the first update");
    assert_eq!(
        doc.compact_counts().live,
        ROWS,
        "{case}: compact first\n{FIX}"
    );
    (Rc::new(RefCell::new(doc)), roots)
}

/// After `act` and one update, the first row alone was refused there.
fn first_row_refused(doc: &Rc<RefCell<Document>>, case: &str) {
    doc.borrow_mut()
        .update(viewport())
        .expect("the change's update");
    let counts = doc.borrow().compact_counts();
    assert_eq!(
        (counts.invalidated, counts.live),
        (1, ROWS - 1),
        "{case}: the first row refused at that update\n{FIX}"
    );
}

#[test]
fn a_rounded_hover_on_the_root_refuses_the_row_under_the_pointer() {
    let case = "`.row:hover` rounds the root (E4)";
    let (doc, _) = admitted(".row:hover { border-radius: 8px; }", case);
    // the body's 8 px margin puts the first row's cell at 8 to 18
    Document::pointer_moved(&doc, [12.0, 12.0]);
    first_row_refused(&doc, case);
}

#[test]
fn a_root_class_that_clips_refuses_the_row() {
    let case = "a root class adds `overflow: hidden` (E3)";
    let (doc, roots) = admitted(".row.off { overflow: hidden; }", case);
    doc.borrow_mut().toggle_classes(roots[0], &[("off", true)]);
    first_row_refused(&doc, case);
}

#[test]
fn a_root_made_static_over_an_absolute_member_refuses_the_row() {
    let case = "a root class makes it static over an absolute member (E5)";
    let (doc, roots) = admitted(".row.off { position: static; }", case);
    doc.borrow_mut().toggle_classes(roots[0], &[("off", true)]);
    first_row_refused(&doc, case);
}
