//! Node-free instance rows (E712 proof mode) deferred as rows of nodes
//! are: each page against the same page with every box built, the eager
//! oracle, through the readers `row_defer_tests.rs` compares. A second
//! template's cell reaches 35px above its row, which the bound refuses
//! for a row of nodes: a bound that read the instance as empty (its
//! members are not arena children, 88df0762) would defer such a row,
//! and the one just below the window would lose its cell.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::instance::{
    Create, Record, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{CompiledSheet, Dom, NodeId, StyleKey, Winners};
use vapors_text::FontSystem;

use super::{Page, VIEWPORT, assert_same, both, deferred, scroll};
use crate::document::Document;

const SCOPE: &str = "vapors-elements/tests/row_defer_node_free.wisp";
const KEYED: &str = ".frow { position: relative; height: 40px; box-sizing: border-box; border-bottom: 1px solid #ccc; } \
    .fname { position: absolute; top: 0; left: 4px; height: 20px; font-size: 12px; } \
    .fcell { position: absolute; top: 25px; left: 150px; width: 10px; height: 10px; background-color: rgb(1 2 3); } \
    .fpill { height: 8px; border-radius: 4px; font-size: 6px; background-color: rgb(7 8 9); } \
    .freach { position: absolute; top: -35px; left: 150px; width: 10px; height: 10px; background-color: rgb(4 5 6); }";
// `.alt .fname` gives the height `.fname` has: toggling `alt` on the list
// restyles each name to the style it had (`change.rs`, E788)
const PAGE: &str = ".scroller { height: 220px; overflow-y: auto; } .list { overflow: hidden; } \
    .alt .fname { height: 20px; } .hot .fname { color: rgb(200 0 0); }";
const ROWS: usize = 60;

const fn key(site: &'static str, classes: &'static [&'static str]) -> StyleKey {
    StyleKey {
        site,
        scope: Some(SCOPE),
        tag: "div",
        classes,
        toggles: &[],
        attributes: &[],
        style: None,
        bound: &[],
        winners: Winners::Unanalysed,
    }
}

static ROW: StyleKey = key(
    "crates/elements/tests/row_defer_node_free.wisp:1",
    &["frow"],
);
static NAME: StyleKey = key(
    "crates/elements/tests/row_defer_node_free.wisp:2",
    &["fname"],
);
static CELL: StyleKey = key(
    "crates/elements/tests/row_defer_node_free.wisp:3",
    &["fcell"],
);
static REACH: StyleKey = key(
    "crates/elements/tests/row_defer_node_free.wisp:4",
    &["freach"],
);

const fn element(key: &'static StyleKey) -> TemplateKind {
    TemplateKind::Element(TemplateElement {
        key,
        create: Create::Keyed,
        hover_fill: false,
        region_root: false,
        bound: &[],
        toggles: &[],
    })
}

/// `<div class="frow"><div class="fname">{name}</div><div class="fcell"></div></div>`
static TEMPLATE: Template = Template {
    site: "crates/elements/tests/row_defer_node_free.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&NAME),
        },
        TemplateNode {
            parent: Some(1),
            kind: TemplateKind::Hole(0),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&CELL),
        },
    ],
};

/// [`TEMPLATE`] with its cell 35px above the row: no bound holds it.
static REACHING: Template = Template {
    site: "crates/elements/tests/row_defer_node_free.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&NAME),
        },
        TemplateNode {
            parent: Some(1),
            kind: TemplateKind::Hole(0),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&REACH),
        },
    ],
};

fn record(index: usize) -> Record {
    RecordBuilder::new(1, 0)
        .text(&format!("order {index}"))
        .finish()
}

fn div(doc: &mut Document, parent: NodeId, class: &str) -> NodeId {
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class);
    doc.append(parent, node);
    node
}

/// The list of instance rows, node-free or node by node, with every box
/// built (`defer` false) or its off-screen rows deferred.
fn page(node_free: bool, defer: bool) -> Page {
    page_of(&TEMPLATE, node_free, defer)
}

/// [`page`] of `template`'s rows.
fn page_of(template: &'static Template, node_free: bool, defer: bool) -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.set_node_free_proof(node_free);
    doc.add_style(CompiledSheet::for_tests(SCOPE, KEYED));
    let body = doc.body();
    let scroller = div(&mut doc, body, "scroller");
    let list = div(&mut doc, scroller, "list");
    let rows = (0..ROWS)
        .map(|index| {
            let root = doc.mount_instance(template, record(index));
            doc.append(list, root);
            root
        })
        .collect();
    doc.add_stylesheet("page.css", PAGE).expect("parses");
    doc.defer_rows(defer);
    doc.update(VIEWPORT).expect("updates");
    Page {
        doc: Rc::new(RefCell::new(doc)),
        scroller,
        list,
        rows,
    }
}

/// The node-free page with every box built and the deferring one.
fn pages() -> (Page, Page) {
    let (full, skip) = (page(true, false), page(true, true));
    assert_eq!(
        skip.doc.borrow().node_free_roots(),
        ROWS,
        "every row stays node-free"
    );
    (full, skip)
}

const FIX: &str = "a node-free row is deferred as its row of nodes is, and a reader sees what the full build \
    shows (row_defer_decide.rs, row_bound.rs, row_record.rs); reproduce: cargo nextest run -p vapors-elements \
    --features e712-node-free row_defer::tests::node_free";

#[test]
fn a_node_free_row_is_deferred_where_the_same_row_of_nodes_is() {
    // Given, When
    let (free, nodes) = (page(true, true), page(false, true));

    // Then
    assert!(
        deferred(&nodes) > ROWS / 2,
        "the control's rows defer\n{FIX}"
    );
    assert_eq!(
        deferred(&free),
        deferred(&nodes),
        "the same rows defer\n{FIX}"
    );
    assert_eq!(
        free.doc.borrow().node_free_roots(),
        ROWS,
        "and each stays node-free\n{FIX}"
    );
}

#[test]
fn a_deferring_node_free_page_shows_what_the_full_build_shows() {
    // Given, When
    let (full, skip) = pages();

    // Then: boxes, padding corners and visibility of every member,
    // the hits on a grid, the hover and the focus
    assert!(deferred(&skip) > ROWS / 2, "rows are deferred\n{FIX}");
    assert_same(VIEWPORT, &full, &skip, "the first update");
}

#[test]
fn a_node_free_row_whose_member_leaves_it_is_built_as_its_row_of_nodes_is() {
    // Given, When: each row's cell 35px above it, so the first row below
    // the window (rows 40px, the scroller 220px) shows its cell
    let full = page_of(&REACHING, true, false);
    let (skip, nodes) = (
        page_of(&REACHING, true, true),
        page_of(&REACHING, false, true),
    );
    let scene = |page: &Page| {
        format!(
            "{:?}",
            page.doc
                .borrow()
                .painted()
                .expect("updated")
                .scene()
                .to_scene()
        )
    };

    // Then: no row is deferred, as no row of nodes is, and the cells show
    assert_eq!(
        deferred(&nodes),
        0,
        "the bound refuses a member outside its row\n{FIX}"
    );
    assert_eq!(
        deferred(&skip),
        0,
        "and the node-free row's member is read\n{FIX}"
    );
    assert_eq!(scene(&full), scene(&skip), "the scenes\n{FIX}");
    assert_same(VIEWPORT, &full, &skip, "the first update");
}

#[test]
fn deferred_node_free_rows_built_by_a_scroll_show_what_the_full_build_shows() {
    // Given
    let (mut full, mut skip) = pages();

    // When, Then
    for y in [100.0, 1000.0, 0.0] {
        both(&mut full, &mut skip, &format!("a scroll to {y}"), |page| {
            scroll(page, y)
        });
    }
}

#[path = "row_defer_node_free_change_tests.rs"]
mod change;
#[path = "row_defer_node_free_region_tests.rs"]
mod region;
