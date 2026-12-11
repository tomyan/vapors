//! A compiled builder builds its root detached and places it once whole
//! (entry 321). Mounted as generated and in the old order, where each
//! root was placed at its creation (`support/in_place.rs`), the same
//! component gives the same document node for node: markup, computed
//! style, border box, click listeners and the a11y tree, and each a11y
//! mirror kept from the document's takes matches a first take. This holds after mounting,
//! after keyed rows and their nested keyed rows are inserted, moved and
//! removed, and after a click runs a row's handler.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use support::in_place::{InPlace, Placements};
use support::mirror_model::Model;
use support::{document, viewport};
use vapors_compiler_examples::detached_rows::{DetachedRows, DetachedRowsProps};
use vapors_dom::{Listeners, NodeId};
use vapors_signals::Signal;

type Rows = Vec<(u32, Vec<u32>)>;

/// The rows after mounting, then after each change: rows and nested rows
/// inserted first and between, moved, removed, emptied and refilled.
fn steps() -> Vec<Rows> {
    vec![
        vec![(1, vec![1, 2]), (2, vec![3])],
        vec![
            (3, vec![]),
            (1, vec![1, 2]),
            (4, vec![5, 6, 7]),
            (2, vec![3]),
        ],
        vec![(2, vec![3, 8]), (4, vec![7, 5]), (1, vec![2]), (3, vec![9])],
        vec![(4, vec![7, 5]), (3, vec![9])],
        vec![],
        vec![(5, vec![1]), (4, vec![5])],
    ]
}

struct Mounted {
    dom: Rc<RefCell<InPlace>>,
    /// The a11y mirror as a platform keeps it, from the document's takes.
    mirror: RefCell<Option<Model>>,
    rows: Signal<Rows>,
    _component: DetachedRows,
}

fn mount(dom: InPlace) -> Mounted {
    let dom = Rc::new(RefCell::new(dom));
    let body = dom.borrow().doc.body();
    let rows = Signal::new(steps()[0].clone());
    let props = DetachedRowsProps { rows };
    let component = DetachedRows::mount(&dom, body, props);
    Mounted {
        dom,
        mirror: RefCell::new(None),
        rows,
        _component: component,
    }
}

/// Everything compared, for each node under the body in tree order.
fn snapshot(dom: &Rc<RefCell<InPlace>>) -> (String, Vec<String>, Vec<String>) {
    let mut dom = dom.borrow_mut();
    let body = dom.doc.body();
    let all = nodes(&dom.doc, body);
    let painted = dom.doc.update(viewport(400.0, 300.0)).expect("updates");
    let boxes: Vec<_> = all
        .into_iter()
        .map(|n| (n, painted.border_box(n)))
        .collect();
    let each = boxes.into_iter().map(|(node, border_box)| {
        // ids are left out: the two documents' ids part once slots are reused
        let clicks = dom.listeners_along(node, "click").expect("in the tree");
        let clicks: Vec<_> = clicks
            .iter()
            .map(|(_, listeners)| listeners.len())
            .collect();
        let style = dom
            .doc
            .computed_style(node)
            .map(|s| s.iter().map(|(_, v)| v.to_css()).collect::<Vec<_>>());
        format!("{border_box:?} {clicks:?} {style:?}")
    });
    let each = each.collect();
    let ax = dom.doc.ax_tree().expect("updated");
    (dom.doc.inner_html(body), each, ax_lines(&ax, 0))
}

/// `mounted`'s snapshot, once its a11y mirror has taken the update and
/// matches what a first take would hold now.
fn observed(mounted: &Mounted) -> (String, Vec<String>, Vec<String>) {
    let snapshot = snapshot(&mounted.dom);
    let mut dom = mounted.dom.borrow_mut();
    let update = dom.doc.take_ax_update().expect("takes");
    let mut mirror = mounted.mirror.borrow_mut();
    match (mirror.as_mut(), update) {
        (None, Some(update)) => *mirror = Some(Model::from_every(&update)),
        (Some(model), Some(update)) => model.apply(&update),
        (_, None) => {}
    }
    let model = mirror.as_ref().expect("the first take holds every node");
    model.assert_mirrors(&dom.doc);
    snapshot
}

/// The a11y tree, a line per node with its depth, ids left out.
fn ax_lines(nodes: &[vapors_elements::AxElement], depth: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for n in nodes {
        let (role, name, value, bounds) = (&n.role, &n.name, &n.value, n.bounds);
        lines.push(format!(
            "{depth} {role} {name:?} {value:?} {:?} {:?} {bounds:?}",
            n.description, n.states
        ));
        lines.extend(ax_lines(&n.children, depth + 1));
    }
    lines
}

fn nodes(doc: &vapors_elements::Document, from: NodeId) -> Vec<NodeId> {
    let mut all = vec![from];
    for child in doc.children(from) {
        all.extend(nodes(doc, child));
    }
    all
}

/// The `.name` span of the row keyed `key`: the row's first child (the
/// list's anchor has none).
fn name_of(dom: &Rc<RefCell<InPlace>>, key: u32) -> NodeId {
    let dom = dom.borrow();
    let list = dom.doc.children(dom.doc.body())[0];
    let names = dom
        .doc
        .children(list)
        .into_iter()
        .filter_map(|row| dom.doc.children(row).first().copied());
    let found = names
        .into_iter()
        .find(|&name| dom.doc.inner_html(name) == key.to_string());
    found.unwrap_or_else(|| panic!("no row shows {key}"))
}

#[test]
fn keyed_rows_built_detached_match_rows_built_in_place_node_for_node() {
    // Given: one component on a document as generated, one in the old order
    let placements = Placements::default();
    let detached = mount(InPlace::learning(document(), &placements));
    let in_place = mount(InPlace::replaying(document(), &placements));
    assert_eq!(observed(&detached), observed(&in_place), "after mounting");

    // When: the rows change, then a row's name is clicked
    for (step, rows) in steps().into_iter().enumerate().skip(1) {
        detached.rows.set(rows.clone());
        in_place.rows.set(rows);

        // Then: the documents agree after each
        assert_eq!(
            observed(&detached),
            observed(&in_place),
            "after step {step}"
        );
    }
    let (name_d, name_p) = (name_of(&detached.dom, 4), name_of(&in_place.dom, 4));
    InPlace::click(&detached.dom, name_d);
    InPlace::click(&in_place.dom, name_p);
    let (after_d, after_p) = (observed(&detached), observed(&in_place));
    assert_eq!(after_d, after_p, "after the click");
    let links = after_d
        .2
        .iter()
        .filter(|line| line.contains(" link \"open\""))
        .count();
    assert_eq!(
        links, 2,
        "each row's open link (a flex item) is in the a11y tree"
    );
    assert!(
        after_d.0.contains("row picked"),
        "the click ran the row's handler: {}",
        after_d.0
    );
    let moved = in_place.dom.borrow().moved;
    assert_eq!(
        moved,
        placements.borrow().len(),
        "every root noted was placed at its creation"
    );
    assert!(
        moved >= 10,
        "the old order placed {moved} roots at creation; every row and nested row is one"
    );
}

#[test]
fn a_builder_with_a_bound_child_keeps_the_old_order() {
    use vapors_compiler_examples::bound_inner_host::{BoundInnerHost, BoundInnerHostProps};
    // Given: a component whose roots have a bound element or a component below them
    let placements = Placements::default();
    let dom = Rc::new(RefCell::new(InPlace::learning(document(), &placements)));
    let body = dom.borrow().doc.body();

    // When: mounted as generated
    let inner = Signal::new(None);
    let _host = BoundInnerHost::mount(&dom, body, BoundInnerHostProps { inner });

    // Then: every root was placed at its creation, so none was built detached
    assert_eq!(placements.borrow().len(), 0, "a root was built detached");
}
