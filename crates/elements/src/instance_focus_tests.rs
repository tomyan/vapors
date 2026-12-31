//! A node-free instance with a focusable template element, which could
//! take focus a template element never reports. The compact mount
//! refuses one first, by its tag (E1) or its attribute, so the proof
//! mode names that clause, as production decides at mount; the risk
//! judge's refusal of rules reading focus (`style/instance_risks.rs`,
//! the user agent's `:focus-visible` included) stays as a defence no
//! mount reaches. Rows with none stay node-free
//! (`instance_style_tests.rs`).

use vapors_dom::StyleKey;
use vapors_dom::instance::{Template, TemplateNode};

use std::cell::RefCell;
use std::rc::Rc;

#[cfg(feature = "e712-node-free")]
use super::test_page::refusal_of;
use super::test_page::{FIX, ROW, SCOPE, cell_boxes, element, page_of, viewport};
use crate::document::Document;

/// A template of a row of `root` and one cell of `key`.
macro_rules! row_of {
    ($key:expr) => {
        row_of!(&ROW, $key)
    };
    ($root:expr, $key:expr) => {
        Template {
            site: "crates/elements/tests/instance_focus.wisp",
            nodes: &[
                TemplateNode {
                    parent: None,
                    kind: element($root, &[("sel", 0)]),
                },
                TemplateNode {
                    parent: Some(0),
                    kind: element($key, &[]),
                },
            ],
        }
    };
}

const fn cell(tag: &'static str, attributes: &'static [(&'static str, &'static str)]) -> StyleKey {
    StyleKey {
        site: "crates/elements/tests/instance_focus.wisp:2",
        scope: Some(SCOPE),
        tag,
        classes: &["cell"],
        toggles: &[],
        attributes,
        style: None,
        bound: &[],
        winners: vapors_dom::Winners::Unanalysed,
    }
}

#[cfg(feature = "e712-node-free")]
static INDEXED: StyleKey = cell("div", &[("tabindex", "0")]);
#[cfg(feature = "e712-node-free")]
static BUTTON: StyleKey = cell("button", &[]);
#[cfg(feature = "e712-node-free")]
static LINK: StyleKey = cell("a", &[("href", "#x")]);
static PLAIN: StyleKey = cell("div", &[]);
#[cfg(feature = "e712-node-free")]
static INDEXED_ROW: Template = row_of!(&INDEXED);
#[cfg(feature = "e712-node-free")]
static BUTTON_ROW: Template = row_of!(&BUTTON);
#[cfg(feature = "e712-node-free")]
static LINK_ROW: Template = row_of!(&LINK);
static PLAIN_ROW: Template = row_of!(&PLAIN);
static INDEXED_ROOT: StyleKey = StyleKey {
    classes: &["row"],
    toggles: &["sel"],
    ..cell("div", &[("tabindex", "0")])
};
static FOCUSABLE_ROOT_ROW: Template = row_of!(&INDEXED_ROOT, &PLAIN);

// proof mode only: asserts a refusal that fails the update,
// where selection makes the row ordinary
#[cfg(feature = "e712-node-free")]
#[test]
fn a_focusable_member_is_refused_at_mount_naming_its_clause() {
    let cases: [(&'static Template, &str); 3] = [
        (&INDEXED_ROW, "carries the attribute tabindex"),
        (
            &BUTTON_ROW,
            "<button> has a tag a compact row does not hold",
        ),
        (&LINK_ROW, "<a> has a tag a compact row does not hold"),
    ];
    for (template, clause) in cases {
        // When: no author rule reads focus
        let why = refusal_of(template, "");

        // Then
        assert!(why.contains(clause), "refused as {why:?}\n{FIX}");
    }
}

// proof mode only: asserts a refusal that fails the update,
// where selection makes the row ordinary
#[cfg(feature = "e712-node-free")]
#[test]
fn an_author_focus_rule_on_a_focusable_member_meets_the_mount_refusal_first() {
    let why = refusal_of(&INDEXED_ROW, ".row .cell:focus { color: red; }");
    assert!(
        why.contains("refused at mount") && why.contains("tabindex"),
        "refused as {why:?}\n{FIX}"
    );
}

#[test]
fn a_member_with_no_way_to_take_focus_stays_node_free_under_focus_rules() {
    // Given: rules reading focus, none of which a plain cell can meet
    let css = ".cell:focus { color: red; } .cell:focus-within { color: blue; }";
    let (mut doc, _) = page_of(&PLAIN_ROW, css, true, 2);

    // When
    let refused = doc.update(viewport()).err();

    // Then
    assert!(refused.is_none(), "{refused:?}\n{FIX}");
    assert_eq!(doc.compact_root_ids().len(), 2, "{FIX}");
}

#[test]
fn a_focusable_root_leaves_its_plain_members_node_free() {
    // Given: the root takes focus itself, as a node
    let (mut doc, _) = page_of(&FOCUSABLE_ROOT_ROW, "", true, 2);

    // When
    let refused = doc.update(viewport()).err();

    // Then
    assert!(refused.is_none(), "{refused:?}\n{FIX}");
    assert_eq!(doc.compact_root_ids().len(), 2, "{FIX}");
}

#[test]
fn a_rule_on_a_focusable_roots_focus_reaches_its_members_boxes() {
    // Given: both pages updated, a rule on the root's own focus
    let css = ".row:focus .cell { width: 30px; }";
    let pages = [true, false].map(|node_free| {
        let (doc, roots) = page_of(&FOCUSABLE_ROOT_ROW, css, node_free, 2);
        let doc = Rc::new(RefCell::new(doc));
        doc.borrow_mut().update(viewport()).expect("updates");
        (doc, roots)
    });

    // When: the first row's root takes focus
    for (doc, roots) in &pages {
        Document::focus(doc, Some(roots[0]));
        doc.borrow_mut().update(viewport()).expect("updates");
    }

    // Then
    let [(ours, our_roots), (theirs, their_roots)] = &pages;
    let expected = cell_boxes(&theirs.borrow(), their_roots);
    assert_eq!(
        expected[0].map(|b| b.width),
        Some(30.0),
        "the control's cell took the focus rule"
    );
    assert_eq!(ours.borrow().compact_root_ids().len(), 2, "{FIX}");
    assert_eq!(cell_boxes(&ours.borrow(), our_roots), expected, "{FIX}");
}
