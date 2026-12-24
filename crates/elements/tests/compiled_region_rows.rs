//! Many copies of a compiled region template (the bench's order row)
//! through the update a page sees: first layout, an idle update, a text
//! edit, rows removed and rows mounted again. Each update must succeed;
//! a region root copying the answers of an alike root must find that
//! root's record (region reuse).

use std::cell::RefCell;
use std::rc::Rc;

use vapors_compiler_examples::region_order_row::{RegionOrderRow, RegionOrderRowProps};
use vapors_dom::Dom;
use vapors_elements::{Document, Viewport};
use vapors_text::FontSystem;

const VIEWPORT: Viewport = Viewport {
    width: 1280.0,
    height: 800.0,
    scale: 1.0,
};

type Doc = Rc<RefCell<Document>>;

fn rows(count: usize) -> (Doc, Vec<RegionOrderRow>) {
    let doc: Doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    let body = doc.borrow().body();
    let mounted = (0..count)
        .map(|_| RegionOrderRow::mount(&doc, body, RegionOrderRowProps::default()))
        .collect();
    (doc, mounted)
}

fn update(doc: &Doc) {
    doc.borrow_mut()
        .update(VIEWPORT)
        .expect("the update succeeds");
}

/// Every node's border box, in tree order, after an update: a region
/// member's is read from its root's record.
fn border_boxes(doc: &Doc) -> Vec<String> {
    let mut doc = doc.borrow_mut();
    let order = tree_order(&doc);
    let painted = doc.update(VIEWPORT).expect("the update succeeds");
    order
        .iter()
        .map(|&node| format!("{node:?} {:?}", painted.border_box(node)))
        .collect()
}

fn tree_order(doc: &Document) -> Vec<vapors_dom::NodeId> {
    let (mut stack, mut order) = (vec![doc.body()], Vec::new());
    while let Some(node) = stack.pop() {
        order.push(node);
        stack.extend(doc.children(node).into_iter().rev());
    }
    order
}

/// Panics naming the first box of `doc` that differs from a page of 100
/// rows given the same `edits` before its first update.
fn assert_boxes_as_fresh(doc: &Doc, edits: impl Fn(&Doc)) {
    let (fresh, _rows) = rows(100);
    edits(&fresh);
    let (ours, theirs) = (border_boxes(doc), border_boxes(&fresh));
    let first = std::iter::zip(&ours, &theirs).position(|(a, b)| a != b);
    assert!(
        first.is_none() && ours.len() == theirs.len(),
        "a box differs from a fresh page's, the first: {:?} against {:?} (a copied region record is wrong: \
         layout/region_held.rs copy_standing); reproduce with cargo nextest run -p vapors-elements --test tests \
         compiled_region_rows",
        first.map(|at| &ours[at]),
        first.map(|at| &theirs[at])
    );
}

#[test]
fn a_hundred_alike_rows_lay_out_on_the_first_update() {
    // Given
    let (doc, _rows) = rows(100);

    // When / Then
    update(&doc);
}

#[test]
fn a_hundred_alike_rows_update_again_when_idle() {
    // Given
    let (doc, _rows) = rows(100);
    update(&doc);

    // When / Then
    update(&doc);
}

/// The first text node under `top`, depth first.
fn first_text(doc: &Document, top: vapors_dom::NodeId) -> vapors_dom::NodeId {
    let mut stack = vec![top];
    while let Some(node) = stack.pop() {
        if doc.current_text(node).is_some() {
            return node;
        }
        stack.extend(doc.children(node).into_iter().rev());
    }
    panic!(
        "no text under {top:?}: the order row template has lost its text (region_order_row.wisp)"
    )
}

/// Sets row `row`'s first text to `words`, returning what it held.
fn set_row_text(doc: &Doc, row: usize, words: &str) -> String {
    let mut doc = doc.borrow_mut();
    let top = doc.children(doc.body())[row];
    let text = first_text(&doc, top);
    let was = doc.current_text(text).expect("a text node").to_owned();
    doc.set_text(text, words);
    was
}

fn edit_row(doc: &Doc, row: usize) {
    set_row_text(doc, row, "edited");
}

fn remove_all_but_each_tenth(doc: &Doc) {
    let mut doc = doc.borrow_mut();
    for (row, node) in doc.children(doc.body()).into_iter().enumerate() {
        if row % 10 != 0 {
            doc.remove(node);
        }
    }
}

#[test]
fn a_hundred_alike_rows_update_after_one_row_is_edited() {
    // Given
    let (doc, _rows) = rows(100);
    update(&doc);

    // When
    edit_row(&doc, 50);

    // Then
    update(&doc);
}

#[test]
fn a_hundred_alike_rows_update_after_nine_in_ten_are_removed() {
    // Given
    let (doc, _rows) = rows(100);
    update(&doc);

    // When
    remove_all_but_each_tenth(&doc);

    // Then
    update(&doc);
}

#[test]
fn a_hundred_alike_rows_update_after_two_rows_are_edited_alike() {
    // Given
    let (doc, _rows) = rows(100);
    update(&doc);

    // When
    edit_row(&doc, 1);
    edit_row(&doc, 11);

    // Then
    update(&doc);
    assert_boxes_as_fresh(&doc, |fresh| {
        edit_row(fresh, 1);
        edit_row(fresh, 11);
    });
}

/// Sets row `row`'s last text to `words`, returning what it held.
fn set_row_last_text(doc: &Doc, row: usize, words: &str) -> String {
    let mut doc = doc.borrow_mut();
    let top = doc.children(doc.body())[row];
    let mut stack = vec![top];
    let mut last = None;
    while let Some(node) = stack.pop() {
        if doc.current_text(node).is_some() {
            last = Some(node);
        }
        stack.extend(doc.children(node).into_iter().rev());
    }
    let text = last.expect("the order row template has text (region_order_row.wisp)");
    let was = doc.current_text(text).expect("a text node").to_owned();
    doc.set_text(text, words);
    was
}

#[test]
fn a_relaid_root_alike_to_an_untouched_one_in_an_edited_row_updates() {
    // Given: row 11's last text changed and laid out
    let (doc, _rows) = rows(100);
    update(&doc);
    let was = set_row_last_text(&doc, 11, "changed");
    update(&doc);

    // When: rows 1 and 11 take one edit, and row 11's last text is put back,
    // so its root holding that text is alike to row 1's, which is untouched
    edit_row(&doc, 1);
    edit_row(&doc, 11);
    set_row_last_text(&doc, 11, &was);

    // Then
    update(&doc);
    assert_boxes_as_fresh(&doc, |fresh| {
        edit_row(fresh, 1);
        edit_row(fresh, 11);
    });
}
