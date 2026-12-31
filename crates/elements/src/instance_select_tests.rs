//! A default document selects compact rows: template rows that meet the
//! selection clauses mount compact with no setting. With selection off,
//! template rows mount node by node: no root is compact, no id is
//! reserved, and a mutation of a row's descendant changes it in place.

use vapors_dom::instance::{
    Create, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{CompiledSheet, Dom, StyleKey};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

const FIX: &str = "see crates/elements/src/instance.rs (Instances::default selects compact rows) and instance_select.rs; \
    reproduce: cargo nextest run -p vapors-elements instance::select_tests";
const SCOPE: &str = "vapors-elements/tests/instance_select.wisp";
const ROWS: usize = 3;

static ROW: StyleKey = key("crates/elements/tests/instance_select.wisp:1", &["row"]);
static CELL: StyleKey = key("crates/elements/tests/instance_select.wisp:2", &["cell"]);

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
        winners: vapors_dom::Winners::Unanalysed,
    }
}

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

/// `<div class="row"><div class="cell"></div></div>`
static TEMPLATE: Template = Template {
    site: "crates/elements/tests/instance_select.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&CELL),
        },
    ],
};

const CSS: &str = ".row { position: relative; height: 20px; } \
    .cell { position: absolute; top: 0; left: 0; width: 10px; height: 10px; background-color: rgb(1 2 3); }";

fn page(select: bool) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    if !select {
        doc.select_compact(false);
    }
    doc.add_style(CompiledSheet::for_tests(SCOPE, CSS));
    let body = doc.body();
    for _ in 0..ROWS {
        let root = doc.mount_instance(&TEMPLATE, RecordBuilder::new(0, 0).finish());
        doc.append(body, root);
    }
    doc.update(Viewport {
        width: 200.0,
        height: 100.0,
        scale: 1.0,
    })
    .expect("the page lays out");
    doc
}

#[test]
fn template_rows_mount_compact_in_a_default_document() {
    // Given, When: a page of template rows in a document left as made,
    // laid out
    let doc = page(true);

    // Then: every row compact, its member's id reserved, no cell a node
    assert!(doc.compact_mounted(), "no compact mount\n{FIX}");
    assert_eq!(doc.compact_root_ids().len(), ROWS, "compact roots\n{FIX}");
    assert_eq!(doc.arena.reserved(), ROWS, "reserved ids\n{FIX}");
    let cells = crate::check::elements(&doc.arena, doc.body())
        .into_iter()
        .filter(|&node| doc.attribute(node, "class") == Some("cell"))
        .count();
    assert_eq!(cells, 0, "cells as nodes\n{FIX}");
}

#[test]
fn template_rows_mount_node_by_node_with_selection_off() {
    // Given, When: a page of template rows, selection off, laid out
    let doc = page(false);

    // Then: no compact mount (so the compact lookups stay off), no
    // compact root, no reserved id, every cell a node
    assert!(!doc.compact_mounted(), "a compact mount\n{FIX}");
    assert_eq!(doc.compact_root_ids(), Vec::new(), "compact roots\n{FIX}");
    assert_eq!(doc.arena.reserved(), 0, "reserved ids\n{FIX}");
    let cells = crate::check::elements(&doc.arena, doc.body())
        .into_iter()
        .filter(|&node| doc.attribute(node, "class") == Some("cell"))
        .count();
    assert_eq!(cells, ROWS, "cells as nodes\n{FIX}");
}

#[test]
fn a_mutation_of_a_template_rows_cell_changes_it_in_place_with_selection_off() {
    // Given: a page of template rows, selection off
    let mut doc = page(false);
    let cell = crate::check::elements(&doc.arena, doc.body())
        .into_iter()
        .find(|&node| doc.attribute(node, "class") == Some("cell"))
        .expect("a cell node");

    // When: a mutation names the cell
    doc.set_attribute(cell, "data-n", "1");

    // Then: the same node holds it, and still nothing is compact
    assert_eq!(doc.attribute(cell, "data-n"), Some("1"), "{FIX}");
    assert_eq!(doc.compact_root_ids(), Vec::new(), "compact roots\n{FIX}");
}
