//! Node-free rows whose cells the compiler marks region roots, as the
//! order rows' avatar, pill and bar cells are (E786: every order row
//! was refused for them). A node-free root stands as one region and
//! builds its members as the template's boxes, each member's mark
//! unused (`instance.rs` `mount_instance`, `boxes_instance.rs`); the
//! deferring page is held to the full build in what it draws, where the
//! pointer finds a member, and what is visible.

use vapors_dom::NodeId;
use vapors_dom::instance::{Create, Template, TemplateElement, TemplateKind, TemplateNode};
use vapors_dom::{StyleKey, Winners};

use super::super::{Page, VIEWPORT, assert_same, both, deferred, scroll};
use super::{CELL, FIX, NAME, ROW, ROWS, SCOPE, element, page_of};
use crate::document::Document;

static PILL: StyleKey = StyleKey {
    site: "crates/elements/tests/row_defer_node_free.wisp:5",
    scope: Some(SCOPE),
    tag: "div",
    classes: &["fpill"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[],
    winners: Winners::Unanalysed,
};

/// `<div class="frow"><div class="fname">{name}</div>
/// <div class="fcell"(region root)><div class="fpill">{name}</div></div></div>`
static REGIONED: Template = Template {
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
            kind: TemplateKind::Element(TemplateElement {
                key: &CELL,
                create: Create::Keyed,
                hover_fill: false,
                region_root: true,
                bound: &[],
                toggles: &[],
            }),
        },
        TemplateNode {
            parent: Some(3),
            kind: element(&PILL),
        },
        TemplateNode {
            parent: Some(4),
            kind: TemplateKind::Hole(0),
        },
    ],
};

/// The node-free page with every box built and the deferring one.
fn pages() -> (Page, Page) {
    let (full, skip) = (
        page_of(&REGIONED, true, false),
        page_of(&REGIONED, true, true),
    );
    assert_eq!(
        skip.doc.borrow().node_free_roots(),
        ROWS,
        "every row stays node-free"
    );
    (full, skip)
}

/// Row `row`'s pill: the cell's child.
fn pill(page: &Page, row: usize) -> NodeId {
    let doc = page.doc.borrow();
    let cell = doc.children(page.rows[row])[1];
    doc.children(cell)[0]
}

#[test]
fn a_node_free_row_whose_cell_is_marked_a_region_root_is_deferred_as_its_row_of_nodes_is() {
    // Given, When
    let (free, nodes) = (
        page_of(&REGIONED, true, true),
        page_of(&REGIONED, false, true),
    );

    // Then
    assert!(
        deferred(&nodes) > ROWS / 2,
        "rows of nodes defer: {}",
        deferred(&nodes)
    );
    assert_eq!(
        deferred(&free),
        deferred(&nodes),
        "the node-free rows defer as many\n{FIX}"
    );
}

#[test]
fn deferred_node_free_rows_with_region_marked_cells_draw_and_answer_as_the_full_build() {
    // Given
    let (mut full, mut skip) = pages();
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

    // Then: at first, then with deferred rows scrolled in and out
    assert_same(VIEWPORT, &full, &skip, "the first update");
    assert_eq!(scene(&full), scene(&skip), "the first scene\n{FIX}");
    for y in [1000.0, 100.0, 0.0] {
        both(&mut full, &mut skip, &format!("scrolled to {y}"), |page| {
            scroll(page, y)
        });
        assert_eq!(scene(&full), scene(&skip), "the scene at {y}\n{FIX}");
    }
    assert!(deferred(&skip) > ROWS / 2, "and rows defer still\n{FIX}");
}

#[test]
fn the_pointer_over_a_pill_in_a_region_marked_cell_finds_it_as_the_full_build_does() {
    // Given: row 1 built, row 30 deferred until a scroll brings it in
    let (mut full, mut skip) = pages();

    for (row, y) in [(1, 0.0), (30, 1100.0)] {
        // When
        both(&mut full, &mut skip, &format!("scrolled to {y}"), |page| {
            scroll(page, y)
        });
        let target = pill(&skip, row);
        let rect = skip
            .doc
            .borrow()
            .painted()
            .expect("updated")
            .border_box(target)
            .expect("the pill has a box");
        let point = [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0];
        both(&mut full, &mut skip, "the pointer over the pill", |page| {
            Document::pointer_moved(&page.doc, point);
        });

        // Then
        for page in [&full, &skip] {
            let doc = page.doc.borrow();
            assert_eq!(
                doc.pointer.hovered,
                Some(target),
                "row {row}'s pill is hovered\n{FIX}"
            );
            assert!(
                doc.painted().expect("updated").is_visible(target),
                "and visible\n{FIX}"
            );
        }
    }
}
