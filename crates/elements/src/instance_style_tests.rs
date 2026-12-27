//! A node-free instance's members against the same template mounted
//! node by node, for the styles the proof mode cannot answer and must
//! refuse (E712 pre-PR review X3, X5) and the root's restyle that must
//! reach the members' boxes (X4).

use vapors_dom::instance::{
    Create, Record, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{CompiledSheet, Dom, NodeId, StyleKey};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::error::ElementError;
use crate::update::Viewport;

pub(super) const SCOPE: &str = "vapors-elements/tests/instance_style.wisp";
pub(super) const FIX: &str = "see crates/elements/src/instance_restyle.rs (the refusals of state and :has() rules) and restyle_pass.rs (the root marked when a member's style changes); reproduce: cargo nextest run -p vapors-elements --features e712-node-free instance_style";

pub(super) static ROW: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_style.wisp:1",
    scope: Some(SCOPE),
    tag: "div",
    classes: &["row"],
    toggles: &["sel"],
    attributes: &[],
    style: None,
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};

static CELL: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_style.wisp:2",
    scope: Some(SCOPE),
    tag: "div",
    classes: &["cell"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};

pub(super) const fn element(
    key: &'static StyleKey,
    toggles: &'static [(&'static str, u16)],
) -> TemplateKind {
    TemplateKind::Element(TemplateElement {
        key,
        create: Create::Keyed,
        hover_fill: false,
        region_root: false,
        bound: &[],
        toggles,
    })
}

/// `<div class="row" class:sel={sel}><div class="cell"></div></div>`
static TEMPLATE: Template = Template {
    site: "crates/elements/tests/instance_style.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW, &[("sel", 0)]),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&CELL, &[]),
        },
    ],
};

const BASE: &str = ".row { position: relative; height: 20px; } \
    .cell { position: absolute; top: 0; left: 0; width: 10px; height: 10px; background-color: rgb(1 2 3); }";

pub(super) fn viewport() -> Viewport {
    Viewport {
        width: 200.0,
        height: 100.0,
        scale: 1.0,
    }
}

fn record(sel: bool) -> Record {
    RecordBuilder::new(0, 0).toggle(sel).finish()
}

/// A document of `rows` rows under `css` (after the base rules), node
/// free or node by node, not yet updated; its rows' roots.
fn page(css: &str, node_free: bool, rows: usize) -> (Document, Vec<NodeId>) {
    page_of(&TEMPLATE, css, node_free, rows)
}

/// [`page`] of `template`'s rows.
pub(super) fn page_of(
    template: &'static Template,
    css: &str,
    node_free: bool,
    rows: usize,
) -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.set_node_free_proof(node_free);
    let text: &'static str = Box::leak(format!("{BASE} {css}").into_boxed_str());
    doc.add_style(CompiledSheet::for_tests(SCOPE, text));
    let body = doc.body();
    let roots = (0..rows)
        .map(|_| {
            let root = doc.mount_instance(template, record(false));
            doc.append(body, root);
            root
        })
        .collect();
    (doc, roots)
}

/// The refusal an update of `css`'s node-free page gives.
pub(super) fn refusal(css: &str) -> String {
    refusal_of(&TEMPLATE, css)
}

/// [`refusal`] for `template`'s rows.
pub(super) fn refusal_of(template: &'static Template, css: &str) -> String {
    let (mut doc, _) = page_of(template, css, true, 2);
    let Err(errors) = doc.update(viewport()) else {
        panic!("{css:?}: the node-free page updated\n{FIX}");
    };
    let refused = errors.iter().find_map(|error| match error {
        ElementError::Refused(why) => Some(why.clone()),
        _ => None,
    });
    refused.unwrap_or_else(|| panic!("{css:?}: no refusal in {errors:?}\n{FIX}"))
}

#[test]
fn a_state_rule_matching_a_member_refuses_naming_the_rule() {
    for css in [
        ".cell:hover { color: red; }",
        ".row .cell:active { color: red; }",
        ".cell:hover:not(:active) { color: red; }",
    ] {
        let why = refusal(css);
        let selector = css.split(" {").next().expect("a rule");
        assert!(why.contains(selector), "{css:?} refused as {why:?}\n{FIX}");
    }
}

#[test]
fn a_has_rule_refuses_naming_the_rule() {
    let why = refusal(".row:has(.cell) { color: red; }");
    assert!(why.contains(".row:has(.cell)"), "refused as {why:?}\n{FIX}");
}

#[test]
fn a_state_rule_on_the_root_alone_is_answered() {
    // the root is a node and takes the pointer's flags itself; the rule
    // reaches no member
    let (mut doc, _) = page(".row:hover { color: red; }", true, 2);
    assert!(doc.update(viewport()).is_ok(), "{FIX}");
}

/// The cell's border box in each row.
fn cell_boxes(doc: &Document, roots: &[NodeId]) -> Vec<Option<crate::layout::BoxRect>> {
    let painted = doc.painted().expect("updated");
    roots
        .iter()
        .map(|&root| painted.border_box(doc.children(root)[0]))
        .collect()
}

/// Both pages of `css` after a theme class on the body, which leaves
/// each root's own style as it was and changes its member's.
fn themed(css: &str) -> ((Document, Vec<NodeId>), (Document, Vec<NodeId>)) {
    let (mut ours, our_roots) = page(css, true, 2);
    let (mut theirs, their_roots) = page(css, false, 2);
    for doc in [&mut ours, &mut theirs] {
        doc.update(viewport()).expect("updates");
        let body = doc.body();
        doc.set_attribute(body, "class", "theme");
        doc.update(viewport()).expect("updates");
    }
    assert_eq!(
        ours.node_free_roots(),
        2,
        "nothing named a member: the rows stay node-free\n{FIX}"
    );
    ((ours, our_roots), (theirs, their_roots))
}

#[test]
fn an_ancestor_class_that_resizes_a_member_reaches_its_box() {
    // When
    let ((ours, our_roots), (theirs, their_roots)) =
        themed(":global(.theme) .cell { width: 30px; }");

    // Then
    let expected = cell_boxes(&theirs, &their_roots);
    assert_eq!(
        expected[0].map(|b| b.width),
        Some(30.0),
        "the control's cell took the theme"
    );
    assert_eq!(cell_boxes(&ours, &our_roots), expected, "{FIX}");
}

/// The painted scene, as `Debug` shows it.
fn scene(doc: &Document) -> String {
    format!("{:?}", doc.painted().expect("updated").scene().to_scene())
}

#[test]
fn an_ancestor_class_that_repaints_a_member_reaches_its_paint() {
    // Given
    let css = ":global(.theme) .cell { background-color: rgb(200 0 0); }";
    let (mut plain, _) = page(css, false, 2);
    plain.update(viewport()).expect("updates");

    // When
    let ((ours, _), (theirs, _)) = themed(css);

    // Then
    assert_ne!(
        scene(&theirs),
        scene(&plain),
        "the control's cell took the theme"
    );
    assert_eq!(scene(&ours), scene(&theirs), "{FIX}");
}
