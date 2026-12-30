//! A compact row's member holds no flag: the pointer's hover and press
//! rest on the row's root. When a rule reading a member's flag makes the
//! row ordinary, the member under the pointer takes the flag in that
//! update, so the rule shows as it does with selection off (T6b).

use std::cell::RefCell;
use std::rc::Rc;

use crate::document::Document;
use crate::dom_keyed::instance::select::CompactCounts;

use super::selected_page::{FIX, ROWS, add_rules, page, scene, viewport};

/// Where the first row's cell is painted: the body's 8 px margin puts it
/// at 8 to 18 on both axes.
const ON_CELL: [f32; 2] = [12.0, 12.0];

/// The page with selection on or off after `point_at` and `rule`, each
/// followed by an update; its scene and compact counts.
fn after_rule(
    selected: bool,
    point_at: fn(&Rc<RefCell<Document>>),
    rule: &str,
) -> (String, CompactCounts) {
    let (mut doc, _) = page("", selected);
    doc.update(viewport()).expect("the first update");
    let doc = Rc::new(RefCell::new(doc));
    point_at(&doc);
    doc.borrow_mut()
        .update(viewport())
        .expect("the pointer's update");
    add_rules(&mut doc.borrow_mut(), rule);
    doc.borrow_mut()
        .update(viewport())
        .expect("the rule's update");
    let doc = doc.borrow();
    (scene(&doc), doc.compact_counts())
}

fn shows_in_the_same_update(point_at: fn(&Rc<RefCell<Document>>), rule: &str, case: &str) {
    // Given, When
    let (ours, counts) = after_rule(true, point_at, rule);
    let (theirs, _) = after_rule(false, point_at, rule);

    // Then: every row refused by the rule (it reads a member's flag) in
    // the style pass, none counted as made ordinary by a mutation, and the
    // member under the pointer styled by it
    assert_eq!(
        (
            counts.invalidated,
            counts.materialised_by_mutation,
            counts.live
        ),
        (ROWS, 0, 0),
        "{case}: counts\n{FIX}"
    );
    assert_ne!(
        ours,
        scene_without(point_at),
        "{case}: the rule shows\n{FIX}"
    );
    assert_eq!(ours, theirs, "{case}: scene as with selection off\n{FIX}");
}

/// The selection-off scene with the pointer placed and no rule added.
fn scene_without(point_at: fn(&Rc<RefCell<Document>>)) -> String {
    after_rule(false, point_at, ".unused { color: red; }").0
}

#[test]
fn a_hover_rule_on_a_member_under_the_pointer_shows_in_the_update_that_materialises_its_row() {
    shows_in_the_same_update(
        |doc| Document::pointer_moved(doc, ON_CELL),
        ".cell:hover { background-color: rgb(9 9 9); }",
        "hover",
    );
}

#[test]
fn an_active_rule_on_a_pressed_member_shows_in_the_update_that_materialises_its_row() {
    shows_in_the_same_update(
        |doc| {
            Document::pointer_moved(doc, ON_CELL);
            Document::pointer_pressed(doc, ON_CELL);
        },
        ".cell:active { background-color: rgb(9 9 9); }",
        "active",
    );
}
