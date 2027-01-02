//! The mixed-row test pages (`tests/pages/mixed_*.wisp`) mounted on a
//! document with compact mounting on or off (the ordinary control),
//! and what the mixed-row tests read of each: the tree, the boxes, the
//! scene, the hits, the focus and the checkboxes.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{NodeId, Required};
use vapors_elements::{Document, Modifiers, Viewport};
use vapors_signals::Signal;

use super::hole_mount::document;
use super::hole_pages::mixed_rows::{MixedRows, MixedRowsProps};
use super::mixed_controls::MixedControls;

/// One row kind of the page: its cells holding elements, its dynamic
/// children, and the page's `kind` prop that shows it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Kind {
    pub cells: usize,
    pub dynamic: usize,
    page: usize,
}

/// Every row kind, as `mixed_rows.wisp` numbers them.
pub(super) const KINDS: [Kind; 6] = [
    Kind {
        cells: 1,
        dynamic: 0,
        page: 0,
    },
    Kind {
        cells: 1,
        dynamic: 1,
        page: 1,
    },
    Kind {
        cells: 1,
        dynamic: 3,
        page: 2,
    },
    Kind {
        cells: 4,
        dynamic: 0,
        page: 3,
    },
    Kind {
        cells: 4,
        dynamic: 1,
        page: 4,
    },
    Kind {
        cells: 4,
        dynamic: 3,
        page: 5,
    },
];

/// The page's window, CSS px: every row of a test in view.
const WINDOW: Viewport = Viewport {
    width: 900.0,
    height: 600.0,
    scale: 1.0,
};

/// A mounted page and the signals that drive it.
pub(super) struct MixedPage {
    pub dom: Rc<RefCell<Document>>,
    pub keys: Signal<Vec<usize>>,
    pub controls: MixedControls,
    _page: MixedRows,
}

impl MixedPage {
    /// `rows` rows of `kind`, mounted compact where they qualify when
    /// `instances`, else node by node; laid out.
    pub(super) fn mount(kind: Kind, rows: usize, instances: bool) -> Self {
        let (dom, body) = document();
        dom.borrow_mut().set_instances(instances);
        let (keys, controls) = (Signal::new((0..rows).collect()), MixedControls::new());
        let props = MixedRowsProps {
            kind: kind.page,
            keys,
            controls: Required::Given(controls),
        };
        let page = MixedRows::mount(&dom, body, props);
        let mounted = Self {
            dom,
            keys,
            controls,
            _page: page,
        };
        mounted.layout();
        mounted
    }

    pub(super) fn layout(&self) {
        let mut doc = self.dom.borrow_mut();
        doc.update(WINDOW).expect("the mixed rows lay out");
    }

    /// A press and release at `point`, then a layout.
    pub(super) fn click(&self, point: [f32; 2]) {
        Document::pointer_moved(&self.dom, point);
        Document::pointer_pressed(&self.dom, point);
        Document::pointer_released(&self.dom, point);
        self.layout();
    }

    /// The pointer moved to `point`, then a layout.
    pub(super) fn point(&self, point: [f32; 2]) {
        Document::pointer_moved(&self.dom, point);
        self.layout();
    }

    /// `key` pressed and released, then a layout.
    pub(super) fn key(&self, key: &str) {
        Document::key_pressed(&self.dom, key, Modifiers::default());
        Document::key_released(&self.dom, key, Modifiers::default());
        self.layout();
    }

    /// The centre of the first element of class `class`, if one is laid out.
    pub(super) fn centre_of(&self, class: &str) -> Option<[f32; 2]> {
        let doc = self.dom.borrow();
        let painted = doc.painted().expect("laid out");
        let node = doc
            .elements()
            .into_iter()
            .find(|&node| has_class(&doc, node, class))?;
        let rect = painted.border_box(node)?;
        Some([rect.x + rect.width / 2.0, rect.y + rect.height / 2.0])
    }

    /// What the tests compare between the page and its control, after
    /// one more update: moving a keyed row leaves a change behind its
    /// update on either page, and the accessibility snapshot refuses a
    /// document changed since its last update.
    pub(super) fn seen(&self) -> Seen {
        self.layout();
        let doc = self.dom.borrow();
        Seen {
            tree: super::mixed_read::tree(&doc),
            boxes: super::mixed_read::boxes(&doc),
            scene: super::mixed_read::scene(&doc),
            hits: super::mixed_read::hits(&doc, WINDOW),
            focus: doc
                .active_element()
                .map(|node| super::mixed_read::identity(&doc, node)),
            checked: (doc.elements().into_iter())
                .filter_map(|node| doc.checked(node))
                .collect(),
            ax: super::mixed_read::ax(&doc),
        }
    }
}

/// Whether `node`'s class list holds `class`.
fn has_class(doc: &Document, node: NodeId, class: &str) -> bool {
    doc.attribute(node, "class")
        .is_some_and(|list| list.split_whitespace().any(|c| c == class))
}

/// The page as the tests compare it: each field is node-id free, so a
/// compact page and its ordinary control compare equal when alike.
#[derive(Debug, PartialEq)]
pub(super) struct Seen {
    pub tree: Vec<String>,
    pub boxes: Vec<Option<[f32; 4]>>,
    pub scene: Vec<String>,
    pub hits: Vec<String>,
    pub focus: Option<String>,
    pub checked: Vec<bool>,
    pub ax: Vec<vapors_elements::AxMirrorNode>,
}
