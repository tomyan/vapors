//! The dashboard's order rows mounted as instances (E712) against the
//! same rows mounted node by node: the same tree and the same boxes
//! after every search step, kept rows kept, removed rows freed in the
//! edit, and no effect or owner per binding.
use crate::app::{Mounted, mount_with};
use crate::headless::{by_class, refresh};
use vapors_dom::NodeId;
use vapors_elements::Document;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/instance.rs and crates/compiler/src/codegen/instance_emit.rs; reproduce: cargo nextest run -p vapors-gui-bench-app instance_rows";

const ROWS: usize = 40;

/// Every node under body in document order: depth, tag or text, and
/// the attributes generated code writes.
fn tree(doc: &Document) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![(doc.body(), 0usize)];
    while let Some((node, depth)) = stack.pop() {
        out.push(describe(doc, node, depth));
        let children = doc.children(node);
        stack.extend(children.into_iter().rev().map(|child| (child, depth + 1)));
    }
    out
}

fn describe(doc: &Document, node: NodeId, depth: usize) -> String {
    match doc.tag(node) {
        Some(tag) => format!(
            "{depth} <{tag} class={:?} style={:?}>",
            doc.attribute(node, "class"),
            doc.attribute(node, "style")
        ),
        None => format!("{depth} {:?}", doc.text(node)),
    }
}

/// Every element's border box in document order.
fn boxes(doc: &Document) -> Vec<Option<[f32; 4]>> {
    let painted = doc.painted().expect("laid out");
    doc.elements()
        .into_iter()
        .map(|node| {
            painted
                .border_box(node)
                .map(|b| [b.x, b.y, b.width, b.height])
        })
        .collect()
}

fn both() -> (Mounted, Mounted) {
    let (instanced, plain) = (mount_with(ROWS, true), mount_with(ROWS, false));
    refresh(&instanced);
    refresh(&plain);
    (instanced, plain)
}

fn assert_same(instanced: &Mounted, plain: &Mounted, step: &str) {
    let (a, b) = (instanced.document.borrow(), plain.document.borrow());
    assert_eq!(tree(&a), tree(&b), "{step}: the trees differ\n{FIX}");
    assert_eq!(boxes(&a), boxes(&b), "{step}: the boxes differ\n{FIX}");
}

#[test]
fn rows_mounted_as_instances_build_the_same_tree_and_boxes_as_node_by_node() {
    // Given
    let (instanced, plain) = both();

    // Then: mounted
    assert_same(&instanced, &plain, "mounted");

    // When: each search step on both
    for (step, text) in [
        ("type z", "z"),
        ("clear", ""),
        ("type n", "n"),
        ("clear again", ""),
    ] {
        instanced.search.set(text.into());
        plain.search.set(text.into());
        refresh(&instanced);
        refresh(&plain);

        // Then
        assert_same(&instanced, &plain, step);
    }
}

#[test]
fn an_instance_row_holds_no_effect_or_owner_of_its_own_bindings() {
    // Given: what the rows hold alive, as every row shown less none shown
    // (the search for `z` shows none; what else it changes is the same
    // in both arms and cancels below)
    let held = |instances: bool| {
        let mounted = mount_with(ROWS, instances);
        refresh(&mounted);
        let shown = vapors_signals::live_counts();
        mounted.search.set("z".into());
        refresh(&mounted);
        assert!(
            by_class(&mounted.document.borrow(), "order-row").is_empty(),
            "z shows no row\n{FIX}"
        );
        let none = vapors_signals::live_counts();
        (shown.owners - none.owners, shown.nodes - none.nodes)
    };

    // When
    let (plain_owners, plain_nodes) = held(false);
    let (owners, nodes) = held(true);

    // Then: each row's 5 binding effects and its kept-dom effect are gone,
    // with the owner each effect has; the keyed row's own stay
    assert_eq!(
        plain_owners - owners,
        6 * ROWS,
        "owners: {owners} against {plain_owners}\n{FIX}"
    );
    assert_eq!(
        plain_nodes - nodes,
        6 * ROWS,
        "reactive nodes: {nodes} against {plain_nodes}\n{FIX}"
    );
}

#[test]
fn kept_rows_keep_their_roots_and_removed_rows_are_freed_in_the_edit() {
    // Given
    let mounted = mount_with(ROWS, true);
    refresh(&mounted);
    let before: Vec<NodeId> = by_class(&mounted.document.borrow(), "order-row");

    // When: a search that keeps some rows, before any update
    mounted.search.set("n".into());

    // Then: the kept rows' roots are the same nodes, the others are gone
    let doc = mounted.document.borrow();
    let after = by_class(&doc, "order-row");
    assert!(
        !after.is_empty() && after.len() < before.len(),
        "the search keeps some rows\n{FIX}"
    );
    assert!(
        after.iter().all(|row| before.contains(row)),
        "a kept row was rebuilt\n{FIX}"
    );
    let gone = before.iter().filter(|row| !after.contains(row));
    for row in gone {
        assert!(
            !doc.contains(*row),
            "a removed row's root is still held after the edit\n{FIX}"
        );
    }
}

#[cfg(feature = "e712-node-free")]
#[test]
#[should_panic(expected = "the root of a node-free instance")]
fn in_the_proof_mode_a_walk_reaching_a_node_free_row_refuses() {
    // Given: rows whose descendants have no node
    let mounted = crate::app::mount_node_free(2);

    // When: a query that would list them
    let _ = mounted.document.borrow().elements();
}

/// The control row's nodes in creation order (elements before their
/// children, each text part a node): the template's numbering.
#[cfg(feature = "e712-node-free")]
fn creation_order(doc: &Document, root: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        out.push(node);
        stack.extend(doc.children(node).into_iter().rev());
    }
    out
}

#[cfg(feature = "e712-node-free")]
fn assert_styles_match(node_free: &Mounted, control: &Mounted, step: &str) {
    let (free, plain) = (node_free.document.borrow(), control.document.borrow());
    let roots = free.node_free_root_ids();
    let rows = by_class(&plain, "order-row");
    assert_eq!(
        roots.len(),
        rows.len(),
        "{step}: the rows shown differ\n{FIX}"
    );
    for (row, (&root, &control_row)) in roots.iter().zip(&rows).enumerate() {
        for (index, &node) in creation_order(&plain, control_row)
            .iter()
            .enumerate()
            .skip(1)
        {
            let expected = plain.tag(node).and_then(|_| plain.used_debug(node));
            let found = free.instance_used_debug(root, index);
            assert_eq!(
                found, expected,
                "{step}: row {row}, template node {index}\n{FIX}"
            );
        }
    }
}

#[cfg(feature = "e712-node-free")]
#[test]
fn a_node_free_rows_template_elements_take_the_used_styles_their_nodes_take() {
    // Given
    let (node_free, control) = (crate::app::mount_node_free(ROWS), mount_with(ROWS, true));
    refresh(&node_free);
    refresh(&control);

    // Then: mounted, and after each search step
    assert_styles_match(&node_free, &control, "mounted");
    for (step, text) in [("type n", "n"), ("clear", "")] {
        node_free.search.set(text.into());
        control.search.set(text.into());
        refresh(&node_free);
        refresh(&control);
        assert_styles_match(&node_free, &control, step);
    }
}

/// The scene as `Debug` shows it, each `TextId` (an index into the
/// painted text table, numbered in cache order) replaced by what it
/// names: the layout's text and its glyphs' ids and places.
#[cfg(feature = "e712-node-free")]
fn scene_of(mounted: &Mounted) -> String {
    let doc = mounted.document.borrow();
    let painted = doc.painted().expect("laid out");
    let shown = format!("{:?}", painted.scene().to_scene());
    let mut out = String::with_capacity(shown.len());
    let mut rest = shown.as_str();
    while let Some(at) = rest.find("TextId(") {
        out.push_str(&rest[..at]);
        let after = &rest[at + "TextId(".len()..];
        let end = after.find(')').expect("TextId(n)");
        let id = vapors_scene::TextId(after[..end].parse().expect("a TextId's number"));
        let layout = painted.text(id);
        let glyphs: Vec<(u32, f32, f32)> = layout.glyphs().map(|g| (g.id, g.x, g.y)).collect();
        out.push_str(&format!("Text({:?} {glyphs:?})", layout.text()));
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(feature = "e712-node-free")]
#[test]
fn a_node_free_row_paints_the_scene_its_nodes_paint_at_each_width_and_search_step() {
    for width in [1280.0, 900.0, 600.0] {
        // Given
        let (node_free, control) = (crate::app::mount_node_free(ROWS), mount_with(ROWS, true));
        crate::headless::refresh_at(&node_free, width);
        crate::headless::refresh_at(&control, width);

        // Then: mounted, and after each search step
        assert_eq!(
            scene_of(&node_free),
            scene_of(&control),
            "mounted at {width}\n{FIX}"
        );
        for (step, text) in [("type n", "n"), ("clear", "")] {
            node_free.search.set(text.into());
            control.search.set(text.into());
            crate::headless::refresh_at(&node_free, width);
            crate::headless::refresh_at(&control, width);
            assert_eq!(
                scene_of(&node_free),
                scene_of(&control),
                "{step} at {width}\n{FIX}"
            );
        }
    }
}
