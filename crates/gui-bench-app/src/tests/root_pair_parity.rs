//! A component whose compact subtree is itself one of its roots
//! (`tests/pages/root_pair.wisp`), held in an `{if}` and a keyed
//! `{for}`, against the same page with instances off: the same tree
//! after mounting, hiding, showing, adding and removing; and, with the
//! node-free feature, hiding and removing every pair leaves the live
//! nodes and reserved slots of the page mounted empty. The block
//! detaches the component by its recorded roots, so a compact root that
//! is placed but not recorded would stay in the document.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_elements::{Document, Viewport};
use vapors_signals::Signal;

use super::hole_mount::document;
use super::hole_pages::root_pairs::{RootPairs, RootPairsProps};
use super::mixed_read::tree;

const FIX: &str = "a compact subtree that is a component's root is not detached with the component \
                   (compiler codegen/instance_subtree_emit.rs `attach`); reproduce: \
                   cargo nextest run -p vapors-gui-bench-app root_pair_parity";

const VIEW: Viewport = Viewport {
    width: 640.0,
    height: 400.0,
    scale: 1.0,
};

/// The page mounted with the signals that hide, show, add and remove.
struct Pairs {
    dom: Rc<RefCell<Document>>,
    shown: Signal<bool>,
    keys: Signal<Vec<usize>>,
    _page: RootPairs,
}

impl Pairs {
    fn mount(instances: bool) -> Self {
        Self::mount_with(instances, true, vec![0, 1, 2])
    }

    fn mount_with(instances: bool, shown: bool, keys: Vec<usize>) -> Self {
        let (dom, body) = document();
        dom.borrow_mut().set_instances(instances);
        let (shown, keys) = (Signal::new(shown), Signal::new(keys));
        let page = RootPairs::mount(&dom, body, RootPairsProps { shown, keys });
        let pairs = Self {
            dom,
            shown,
            keys,
            _page: page,
        };
        pairs.update();
        pairs
    }

    fn update(&self) {
        self.dom
            .borrow_mut()
            .update(VIEW)
            .expect("the page updates");
    }

    fn tree(&self) -> Vec<String> {
        tree(&self.dom.borrow())
    }
}

/// One step, applied alike to the page and its control.
type Step = (&'static str, fn(&Pairs));

const STEPS: [Step; 5] = [
    ("hide the if", |pairs| pairs.shown.set(false)),
    ("show the if", |pairs| pairs.shown.set(true)),
    ("add a row", |pairs| pairs.keys.update(|keys| keys.push(3))),
    ("remove row 1", |pairs| {
        pairs.keys.update(|keys| keys.retain(|&k| k != 1));
    }),
    ("remove every row", |pairs| pairs.keys.set(Vec::new())),
];

#[test]
fn a_compact_root_leaves_with_its_component_as_the_control_does() {
    // Given
    let (ours, control) = (Pairs::mount(true), Pairs::mount(false));
    let live = ours.dom.borrow().compact_counts().live;
    assert_eq!(live, 4, "each pair's cell mounts compact\n{FIX}");
    assert_eq!(ours.tree(), control.tree(), "mounted\n{FIX}");

    for (step, apply) in STEPS {
        // When
        for pairs in [&ours, &control] {
            apply(pairs);
            pairs.update();
        }

        // Then
        assert_eq!(ours.tree(), control.tree(), "after {step}\n{FIX}");
    }
}

/// Counts the document's nodes and reserved slots, which only the
/// node-free feature's probes read; the unit tier runs this test with
/// it (xtask `steps_node_free.rs`).
#[cfg(feature = "e712-node-free")]
#[test]
fn hiding_and_removing_every_pair_frees_what_it_held() {
    for instances in [true, false] {
        // Given
        let empty = Pairs::mount_with(instances, false, Vec::new());
        let pairs = Pairs::mount(instances);

        // When
        pairs.shown.set(false);
        pairs.keys.set(Vec::new());
        pairs.update();

        // Then
        let counts = |pairs: &Pairs| {
            let doc = pairs.dom.borrow();
            (doc.live_nodes(), doc.reserved_slots())
        };
        assert_eq!(
            counts(&pairs),
            counts(&empty),
            "instances {instances}\n{FIX}"
        );
    }
}
