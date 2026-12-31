//! Node-free instances made ordinary after a paint, by an accessibility
//! consumer attaching or by a write to a member: the update's kept-paint
//! check (`kept_paint_check.rs`) holds the kept paint to a new one. A row
//! far outside the list's view leaves its new boxes unpainted
//! (`paint_skip.rs`); their visibility is noted after the row's old part
//! is dropped, since that part listed the same ids as its members.

use vapors_dom::instance::{
    Create, Record, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{CompiledSheet, Dom, NodeId, StyleKey, Winners};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 240.0,
    scale: 1.0,
};

const SCOPE: &str = "vapors-elements/tests/row_defer_node_free.wisp";
const KEYED: &str = ".frow { position: relative; height: 40px; box-sizing: border-box; border-bottom: 1px solid #ccc; } \
    .fname { position: absolute; top: 0; left: 4px; height: 20px; font-size: 12px; } \
    .fcell { position: absolute; top: 25px; left: 150px; width: 10px; height: 10px; background-color: rgb(1 2 3); } \
    .frow.clip { overflow: hidden; }";
/// The page's own sheet, global: `.tight .fcell` clips a member, which
/// refuses every compact row from outside it (`instance_materialise_paint_defer_tests.rs`).
const PAGE: &str = ".scroller { height: 220px; overflow-y: auto; } .list { overflow: hidden; } \
    .tight .fcell { overflow: hidden; }";
const ROWS: usize = 60;

const FIX: &str = "a box left unpainted has its visibility noted after the dropped parts leave (paint_partial.rs); \
    reproduce: cargo nextest run -p vapors-elements --features e712-node-free materialise_paint_tests";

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

/// The row's key lists the `clip` toggle, which refuses a compact row
/// at a later update (`instance_materialise_paint_defer_tests.rs`).
static ROW: StyleKey = StyleKey {
    toggles: &["clip"],
    ..key(
        "crates/elements/tests/row_defer_node_free.wisp:1",
        &["frow"],
    )
};
static NAME: StyleKey = key(
    "crates/elements/tests/row_defer_node_free.wisp:2",
    &["fname"],
);
static CELL: StyleKey = key(
    "crates/elements/tests/row_defer_node_free.wisp:3",
    &["fcell"],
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

/// The node-free list, updated once, its rows off screen deferred when
/// `defer` (`layout/row_defer.rs`).
fn page(defer: bool) -> (Document, Vec<NodeId>) {
    let (doc, rows) = built(defer, |doc| doc.compact_for_tests(true));
    assert_eq!(
        doc.compact_root_ids().len(),
        ROWS,
        "every row is node-free; {FIX}"
    );
    (doc, rows)
}

/// The list with `compact` choosing how its rows mount, updated once.
fn built(defer: bool, compact: fn(&mut Document)) -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    compact(&mut doc);
    doc.defer_rows(defer);
    doc.add_style(CompiledSheet::for_tests(SCOPE, KEYED));
    let body = doc.body();
    let scroller = div(&mut doc, body, "scroller");
    let list = div(&mut doc, scroller, "list");
    let rows: Vec<NodeId> = (0..ROWS)
        .map(|index| {
            let root = doc.mount_instance(&TEMPLATE, record(index));
            doc.append(list, root);
            root
        })
        .collect();
    doc.add_stylesheet("page.css", PAGE).expect("parses");
    doc.update(VIEWPORT).expect("updates");
    (doc, rows)
}

#[test]
fn an_accessibility_consumer_attached_after_a_paint_keeps_the_paint_a_new_one_makes() {
    // Given
    let (mut doc, rows) = page(true);

    // When: attaching makes every instance ordinary
    let _ = doc.ax_mirror_attach("materialise-paint").expect("attaches");
    doc.update(VIEWPORT).expect("updates");

    // Then: the update's kept-paint check passed, and every row's
    // elements are visible, those left unpainted far below the view too
    assert_eq!(
        doc.compact_root_ids().len(),
        0,
        "every row is ordinary; {FIX}"
    );
    for &row in &rows {
        assert_visible(&doc, row);
    }
    assert!(
        !left_unpainted(&doc, rows[0]),
        "the first row is painted; {FIX}"
    );
    assert!(
        left_unpainted(&doc, rows[ROWS - 1]),
        "the last row is left unpainted; {FIX}"
    );
}

/// Writes an attribute to row `row`'s name, which makes that row's
/// instance ordinary, and updates: the update's kept-paint check holds.
/// Returns whether the row's new boxes were left unpainted.
fn write_member_of(row: usize, defer: bool) -> bool {
    // Given
    let (mut doc, rows) = page(defer);

    // When
    let name = doc.children(rows[row])[0];
    doc.set_attribute(name, "data-note", "changed");
    doc.update(VIEWPORT).expect("updates");

    // Then: the update's kept-paint check passed, and the row's elements
    // are visible as a new paint makes them
    assert_eq!(
        doc.compact_root_ids().len(),
        ROWS - 1,
        "that row is ordinary; {FIX}"
    );
    assert_visible(&doc, rows[row]);
    left_unpainted(&doc, rows[row])
}

/// The elements under `row`: its name and its cell.
fn elements_of(doc: &Document, row: NodeId) -> [NodeId; 2] {
    let children = doc.children(row);
    [children[0], children[1]]
}

/// Panics unless the last paint holds `row`'s name and cell visible.
fn assert_visible(doc: &Document, row: NodeId) {
    let painted = doc.painted().expect("painted");
    for node in elements_of(doc, row) {
        assert!(
            painted.is_visible(node),
            "{node:?} under {row:?} is visible; {FIX}"
        );
    }
}

/// Whether the last paint left `row`'s name and cell boxes unpainted:
/// both or neither, else a panic.
fn left_unpainted(doc: &Document, row: NodeId) -> bool {
    let painted = doc.painted().expect("painted");
    let left = elements_of(doc, row).map(|node| {
        let slot = doc.boxes.slot_of(node).expect("a box of its own");
        painted.unpainted.holds(slot)
    });
    assert_eq!(left[0], left[1], "{row:?}'s boxes are left alike; {FIX}");
    left[0]
}

#[test]
fn a_member_of_a_far_row_written_after_a_paint_keeps_the_paint_a_new_one_makes() {
    // rows not deferred: with deferral the far row, once ordinary, is
    // built as its own box alone and has no new boxes to leave
    // unpainted (`instance_materialise_paint_defer_tests.rs` holds that
    // case)
    let left = write_member_of(ROWS - 1, false);
    assert!(
        left,
        "the last row lies far below the view: its new boxes are left unpainted; {FIX}"
    );
}

#[test]
fn a_member_of_a_row_in_view_written_after_a_paint_keeps_the_paint_a_new_one_makes() {
    let left = write_member_of(0, true);
    assert!(
        !left,
        "the first row is in view: its new boxes are painted; {FIX}"
    );
}

#[path = "instance_materialise_paint_defer_tests.rs"]
mod defer;

#[path = "instance_cleanup_tests.rs"]
mod cleanup;

#[path = "instance_reorder_tests.rs"]
mod reorder;

#[path = "instance_member_reach_tests.rs"]
mod member_reach_tests;

#[path = "instance_ax_take_tests.rs"]
mod ax_take_tests;
