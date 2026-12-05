//! A change of `:hover`, `:active` or a focus flag visits the elements
//! that held the flag and those that take it, however many elements the
//! document has (docs/plans/flag-holders.md).

use std::cell::RefCell;
use std::rc::Rc;

use vapors_css::tree::States;
use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 100.0,
    height: 100.0,
    scale: 1.0,
};

const SHEET: &str = "body { margin: 0; } .list { height: 40px; overflow: auto; } \
    .row { height: 20px; } .row:hover { background-color: #00ff00; }";

/// The most a click may visit: it moves `:active` twice and the three
/// focus flags once, each along a chain of four elements (html, body,
/// .list, .row) that held it and four that take it.
const MOST: usize = 5 * 8;

struct Page {
    doc: Rc<RefCell<Document>>,
    list: NodeId,
    rows: Vec<NodeId>,
}

/// body > .list (40 px, scrolling) > `count` focusable .row (20 px
/// each); the pointer rests on the first row, and the counts start
/// from there.
fn page(count: usize) -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let list = doc.create_element("div");
    doc.set_attribute(list, "class", "list");
    doc.append(body, list);
    let rows: Vec<NodeId> = (0..count)
        .map(|_| {
            let row = doc.create_element("div");
            doc.set_attribute(row, "class", "row");
            doc.set_attribute(row, "tabindex", "0");
            doc.append(list, row);
            row
        })
        .collect();
    doc.add_stylesheet("app.css", SHEET).expect("parses");
    let doc = Rc::new(RefCell::new(doc));
    update(&doc);
    Document::pointer_moved(&doc, [5.0, 5.0]);
    update(&doc);
    take_visits(&doc);
    Page { doc, list, rows }
}

fn update(doc: &Rc<RefCell<Document>>) {
    doc.borrow_mut().update(VIEWPORT).expect("updates");
}

/// The elements flag changes visited since the last call.
fn take_visits(doc: &Rc<RefCell<Document>>) -> usize {
    std::mem::take(&mut doc.borrow_mut().flags.visits)
}

/// What `act` visits on a page of `count` rows.
fn visits(count: usize, act: impl Fn(&Page)) -> usize {
    let page = page(count);
    act(&page);
    take_visits(&page.doc)
}

/// `act` visits some elements, the same number at 10 and at 1,000 rows,
/// and no more than a click may.
fn assert_bounded(act: impl Fn(&Page)) {
    let (few, many) = (visits(10, &act), visits(1000, &act));
    assert!(few > 0, "the action moves no flag");
    assert_eq!(few, many, "visits at 10 rows and at 1,000");
    assert!(few <= MOST, "{few} visits, {MOST} at most");
}

#[test]
fn a_hover_moved_to_the_next_row_visits_the_two_chains() {
    assert_bounded(|page| Document::pointer_moved(&page.doc, [5.0, 25.0]));
}

#[test]
fn a_scroll_that_moves_a_row_under_the_pointer_visits_the_two_chains() {
    assert_bounded(|page| {
        // When: the second row comes under the resting pointer
        assert!(page.doc.borrow_mut().scroll_node_by(page.list, [0.0, 20.0]));
        update(&page.doc);
        // Then: the hover moved to it
        assert_eq!(page.doc.borrow().update_counts().hovers_tested, 1);
    });
}

#[test]
fn a_click_on_a_focusable_row_visits_its_chain() {
    assert_bounded(|page| {
        Document::pointer_pressed(&page.doc, [5.0, 5.0]);
        Document::pointer_released(&page.doc, [5.0, 5.0]);
        assert_eq!(page.doc.borrow().active_element(), Some(page.rows[0]));
    });
}

#[test]
fn a_focus_moved_to_another_row_visits_the_two_chains() {
    assert_bounded(|page| {
        Document::focus(&page.doc, Some(page.rows[0]));
        Document::focus(&page.doc, Some(page.rows[1]));
        assert_eq!(page.doc.borrow().active_element(), Some(page.rows[1]));
    });
}

#[test]
fn a_pointer_leaving_the_window_visits_the_hovered_chain() {
    assert_bounded(|page| Document::pointer_left(&page.doc));
}

#[test]
fn a_pointer_leaving_the_window_while_pressed_visits_the_two_chains() {
    assert_bounded(|page| {
        Document::pointer_pressed(&page.doc, [5.0, 5.0]);
        Document::pointer_left(&page.doc);
    });
}

#[test]
fn a_pointer_moved_within_its_row_visits_nothing() {
    // Given
    let page = page(10);

    // When
    Document::pointer_moved(&page.doc, [6.0, 7.0]);

    // Then
    assert_eq!(take_visits(&page.doc), 0);
}

/// Whether `node`, an element, has `flag` set.
fn holds(doc: &Document, node: NodeId, flag: States) -> bool {
    let element = doc.arena.get(node, "holds").element().expect("an element");
    element.states.contains(flag)
}

#[test]
fn an_element_not_under_the_root_takes_no_flag_alone() {
    // Given: an element made and placed nowhere
    let mut doc = Document::new(FontSystem::bundle_only());
    let apart = doc.create_element("div");

    // When
    doc.set_flag_on(States::FOCUS, Some(apart));

    // Then
    assert!(!holds(&doc, apart, States::FOCUS));
    assert_eq!(doc.flags.visits, 0);
}

#[test]
fn a_chain_not_under_the_root_takes_no_flag() {
    // Given: an element in a parent that is placed nowhere
    let mut doc = Document::new(FontSystem::bundle_only());
    let (parent, child) = (doc.create_element("div"), doc.create_element("div"));
    doc.append(parent, child);

    // When
    doc.set_flag_chain(States::HOVER, Some(child));

    // Then
    assert!(!holds(&doc, child, States::HOVER) && !holds(&doc, parent, States::HOVER));
    assert_eq!(doc.flags.visits, 0);
}

#[test]
fn a_text_node_gives_its_ancestors_the_flag_and_takes_none() {
    // Given
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let text = doc.create_text("text");
    doc.append(body, text);

    // When
    doc.set_flag_chain(States::HOVER, Some(text));

    // Then: body and html, the two elements of the chain
    assert!(holds(&doc, body, States::HOVER) && holds(&doc, doc.root(), States::HOVER));
    assert_eq!(doc.flags.visits, 2);
}
