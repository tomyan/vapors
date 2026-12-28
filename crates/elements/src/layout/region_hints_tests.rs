//! The compiler's region marks (`Dom::__hint_region_root`) on copies of
//! the two gui-bench templates (compiler-examples `region_*.wisp`, held
//! equal to the bench's by vapors-compiler) are the roots the run-time
//! chooser forms there, and each forms a record (E559 P2 slice 2).

use std::cell::RefCell;
use std::rc::Rc;

use vapors_compiler_examples::region_message_card::{RegionMessageCard, RegionMessageCardProps};
use vapors_compiler_examples::region_order_row::{RegionOrderRow, RegionOrderRowProps};
use vapors_dom::NodeId;
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::VIEWPORT;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/compiler/src/codegen/region_select.rs (marks) and crates/elements/src/layout/region_walk.rs (chooser); reproduce: cargo nextest run -p vapors-elements region::hints";

/// The elements under `root` the compiler hinted, in tree order.
fn hinted(doc: &Document, root: NodeId) -> Vec<NodeId> {
    let mut found = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if doc
            .arena
            .get(node, "hinted")
            .element()
            .is_some_and(|e| e.region_hint)
        {
            found.push(node);
        }
        stack.extend(doc.children(node).into_iter().rev());
    }
    found
}

/// A document with `mount` run under its body, laid out with regions
/// `on`, `hint` given the body first; the component is returned too:
/// dropping it disposes its effects.
fn mounted<C>(
    on: bool,
    mount: impl FnOnce(&Rc<RefCell<Document>>, NodeId) -> C,
    hint: impl FnOnce(&mut Document, NodeId),
) -> (Rc<RefCell<Document>>, C) {
    let doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    doc.borrow_mut().boxes.regions_off = !on;
    let body = doc.borrow().body();
    let component = mount(&doc, body);
    hint(&mut doc.borrow_mut(), body);
    doc.borrow_mut().update(VIEWPORT).expect("updates");
    (doc, component)
}

fn assert_marks_are_the_runtime_roots(doc: &Document, marks: usize) {
    let body = doc.body();
    let hints = hinted(doc, body);
    assert_eq!(hints.len(), marks, "{FIX}");
    assert_eq!(doc.region_roots(body), hints, "{FIX}");
    for &root in &hints {
        assert!(
            doc.region_record(root).is_ok_and(|r| !r.members.is_empty()),
            "{root:?}; {FIX}"
        );
    }
}

#[test]
fn an_order_rows_four_marks_are_the_roots_the_runtime_chooses() {
    // When
    let (doc, _component) = mounted(
        false,
        |doc, body| RegionOrderRow::mount(doc, body, RegionOrderRowProps::default()),
        |_, _| {},
    );

    // Then: the number, customer (a rounded avatar, a centred text, and
    // the name), status (a rounded pill) and amount cells
    assert_marks_are_the_runtime_roots(&doc.borrow(), 4);
}

#[test]
fn a_message_cards_mark_is_the_root_the_runtime_chooses() {
    // When
    let (doc, _component) = mounted(
        false,
        |doc, body| RegionMessageCard::mount(doc, body, RegionMessageCardProps::default()),
        |_, _| {},
    );

    // Then
    assert_marks_are_the_runtime_roots(&doc.borrow(), 1);
}

/// The boxes laid out: every slot not vacant.
fn boxes(doc: &Document) -> usize {
    let placed = &doc.boxes.placed.boxes;
    placed
        .iter()
        .filter(|b| !matches!(b.content, crate::layout::Content::Vacant))
        .count()
}

/// Boxes with regions off and on, and the regions' members, for `mount`.
/// With regions on, the roots the run-time chooser forms with regions
/// off are hinted, as the compiler would hint them, so that this slice's
/// counts do not wait on the compiler's marks.
fn removed<C>(mount: fn(&Rc<RefCell<Document>>, NodeId) -> C) -> (usize, usize, usize) {
    let (off, _off) = mounted(false, mount, |_, _| {});
    let roots = off.borrow().region_roots(off.borrow().body());
    let hint = |doc: &mut Document, _| {
        for &root in &roots {
            doc.arena
                .get_mut(root, "hint")
                .element_mut()
                .expect("an element")
                .region_hint = true;
        }
    };
    let (on, _on) = mounted(true, mount, hint);
    let on = on.borrow();
    let members = on.boxes.regions.records().map(|r| r.members.len()).sum();
    let (before, after) = (boxes(&off.borrow()), boxes(&on));
    eprintln!(
        "boxes off {before} on {after}, roots {}, members {members}, {:?}, map bytes {}",
        roots.len(),
        on.boxes.region_counts,
        on.boxes.regions.bytes()
    );
    (before, after, members)
}

#[test]
fn an_order_row_lays_out_ten_fewer_boxes_with_regions_on() {
    // When: the number and amount cells each lose a span and its text
    // run (P1 census: 4 of 18), the status cell its pill and its run,
    // the customer cell its avatar, its name and their two runs
    let (off, on, members) =
        removed(|doc, body| RegionOrderRow::mount(doc, body, RegionOrderRowProps::default()));

    // Then
    assert_eq!((off - on, members), (10, 5), "{FIX}");
}

#[test]
fn a_message_card_lays_out_seven_fewer_boxes_with_regions_on() {
    // When: the text column loses its head, two labels, body and their runs (P1 census: 7 of 11)
    let (off, on, members) =
        removed(|doc, body| RegionMessageCard::mount(doc, body, RegionMessageCardProps::default()));

    // Then
    assert_eq!((off - on, members), (7, 4), "{FIX}");
}
