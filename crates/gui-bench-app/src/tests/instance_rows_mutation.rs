//! A mutating call that names a node-free row's descendant, or changes
//! its root's children, first makes the row ordinary in place (E712
//! R4): the descendants keep their reserved ids as nodes, the row stops
//! being node-free, and the row's markup, styles and scene equal the
//! control's after the same call. Removal stays synchronous.
use super::instance_rows_node_free::{creation_order, scene_of};
use super::instance_rows_order::{order_row_roots, order_rows, other_reserved_slots};
use crate::app::{Mounted, mount_with};
use crate::headless::{by_class, refresh};
use vapors_dom::{BoundProperty, BoundValue, Dom, Event, NodeId};
use vapors_elements::Document;

const ROWS: usize = 4;
const FIX: &str = "see crates/elements/src/instance_materialise.rs (a mutation makes a node-free row ordinary in place); reproduce: cargo nextest run -p vapors-gui-bench-app --features e712-node-free instance_rows_mutation";

/// Where a call lands: the first row's element of `class`, its first
/// child (`text`), or the row's root (`class` empty).
struct Target {
    class: &'static str,
    text: bool,
}

struct Case {
    name: &'static str,
    target: Target,
    call: fn(&mut Document, NodeId),
}

const fn at(class: &'static str, text: bool) -> Target {
    Target { class, text }
}

const CASES: &[Case] = &[
    Case {
        name: "set_attribute on a descendant",
        target: at("pill", false),
        call: |doc, node| doc.set_attribute(node, "data-mark", "1"),
    },
    Case {
        name: "set_text on a descendant's text",
        target: at("pill", true),
        call: |doc, node| doc.set_text(node, "Changed"),
    },
    Case {
        name: "append to a descendant",
        target: at("pill", false),
        call: |doc, node| {
            let text = doc.create_text("!");
            doc.append(node, text);
        },
    },
    Case {
        name: "remove a descendant",
        target: at("fill", false),
        call: |doc, node| doc.remove(node),
    },
    Case {
        name: "listen on a descendant",
        target: at("pill", false),
        call: |doc, node| doc.listen(node, "click", Box::new(|_: &mut Event| {})),
    },
    Case {
        name: "append to the root",
        target: at("", false),
        call: |doc, node| {
            let text = doc.create_text("tail");
            doc.append(node, text);
        },
    },
    Case {
        name: "bind_style on a descendant",
        target: at("fill", false),
        call: |doc, node| doc.bind_style(node, BoundProperty::Width, BoundValue::Length(60.0)),
    },
    Case {
        name: "toggle_classes on a descendant",
        target: at("c-amount", false),
        call: |doc, node| doc.toggle_classes(node, &[("at-end", true)]),
    },
];

fn both() -> (Mounted, Mounted) {
    let (node_free, control) = (crate::app::mount_node_free(ROWS), mount_with(ROWS, false));
    refresh(&node_free);
    refresh(&control);
    (node_free, control)
}

/// The control's first row in template order (its numbering).
fn control_row(control: &Document) -> Vec<NodeId> {
    creation_order(control, by_class(control, "order-row")[0])
}

/// The target's template index, found in the control's first row.
fn template_index(control: &Document, target: &Target) -> usize {
    let row = control_row(control);
    if target.class.is_empty() {
        return 0;
    }
    let element = by_class(control, target.class)[0];
    let node = if target.text {
        control.children(element)[0]
    } else {
        element
    };
    row.iter().position(|&at| at == node).expect("in the row")
}

/// The node-free row's id for template index `index`.
fn node_free_id(doc: &Document, root: NodeId, index: usize) -> NodeId {
    match index {
        0 => root,
        _ => doc.reserved_ids(root)[index - 1],
    }
}

/// Each node of `row` as the template index of `before` it held, `None`
/// for a node made by the call.
fn as_indices(row: &[NodeId], before: &[NodeId]) -> Vec<Option<usize>> {
    let place = |node: &NodeId| before.iter().position(|at| at == node);
    row.iter().map(place).collect()
}

fn used_styles(doc: &Document, row: &[NodeId]) -> Vec<Option<String>> {
    row.iter()
        .map(|&node| doc.tag(node).and_then(|_| doc.used_debug(node)))
        .collect()
}

/// Applies `case` to the first row of both, refreshed.
fn apply(case: &Case, node_free: &Mounted, control: &Mounted) {
    let index = template_index(&control.document.borrow(), &case.target);
    let theirs = control_row(&control.document.borrow())[index];
    (case.call)(&mut control.document.borrow_mut(), theirs);
    let root = order_row_roots(&node_free.document.borrow())[0];
    let ours = node_free_id(&node_free.document.borrow(), root, index);
    (case.call)(&mut node_free.document.borrow_mut(), ours);
    refresh(node_free);
    refresh(control);
}

#[test]
fn a_mutation_makes_the_row_ordinary_with_its_ids() {
    for case in CASES {
        // Given
        let (node_free, control) = both();
        let root = order_row_roots(&node_free.document.borrow())[0];
        let ours_before = creation_order(&node_free.document.borrow(), root);
        let theirs_before = control_row(&control.document.borrow());

        // When
        apply(case, &node_free, &control);

        // Then
        let (ours, theirs) = (node_free.document.borrow(), control.document.borrow());
        let name = case.name;
        assert_eq!(order_rows(&ours), ROWS - 1, "{name}\n{FIX}");
        let (ours_row, theirs_row) = (creation_order(&ours, root), control_row(&theirs));
        assert_eq!(
            as_indices(&ours_row, &ours_before),
            as_indices(&theirs_row, &theirs_before),
            "{name}: the row's ids\n{FIX}"
        );
        assert_eq!(
            ours.inner_html(root),
            theirs.inner_html(theirs_row[0]),
            "{name}: the row's markup\n{FIX}"
        );
    }
}

#[test]
fn a_mutated_row_takes_the_controls_styles_and_scene() {
    for case in CASES {
        // Given
        let (node_free, control) = both();
        let root = order_row_roots(&node_free.document.borrow())[0];

        // When
        apply(case, &node_free, &control);

        // Then
        let name = case.name;
        {
            let (ours, theirs) = (node_free.document.borrow(), control.document.borrow());
            assert_eq!(
                used_styles(&ours, &creation_order(&ours, root)),
                used_styles(&theirs, &control_row(&theirs)),
                "{name}: the row's used styles\n{FIX}"
            );
        }
        assert_eq!(scene_of(&node_free), scene_of(&control), "{name}\n{FIX}");
    }
}

#[test]
fn a_mutated_rows_nodes_are_freed_in_its_removal() {
    // Given: the first row made ordinary by a mutation
    let (node_free, control) = both();
    let root = order_row_roots(&node_free.document.borrow())[0];
    apply(&CASES[0], &node_free, &control);
    let row = creation_order(&node_free.document.borrow(), root);

    // When: the search hides every row
    node_free.search.set("z".into());

    // Then: freed in the edit, before any frame
    let doc = node_free.document.borrow();
    assert!(row.iter().all(|&id| !doc.contains(id)), "{FIX}");
    assert_eq!(doc.reserved_slots(), other_reserved_slots(&doc), "{FIX}");
}
