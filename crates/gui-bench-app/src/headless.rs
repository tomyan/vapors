//! The dashboard driven without a window: mounted and laid out at a
//! viewport, clicked through the document's pointer events, and its
//! elements found and their boxes read. The tests (`tests/support.rs`)
//! and the microbench's scenarios (`microbench.rs`) use these.
use crate::app::{Mounted, mount};
use crate::dashboard::WINDOW;
use vapors_dom::NodeId;
use vapors_elements::{Document, Viewport};

/// A border box: x, y, width, height in CSS pixels.
pub type Rect = [f32; 4];

/// The dashboard with `rows` messages and orders, mounted and laid out.
pub fn with_rows(rows: usize) -> Mounted {
    let mounted = mount(rows);
    refresh(&mounted);
    mounted
}

/// Lays the dashboard out in the spec's window.
pub fn refresh(mounted: &Mounted) {
    refresh_at(mounted, WINDOW.0);
}

/// Lays the dashboard out in a window `width` wide and the spec's height.
pub fn refresh_at(mounted: &Mounted, width: f32) {
    let viewport = Viewport {
        width,
        height: WINDOW.1,
        scale: 1.0,
    };
    mounted
        .document
        .borrow_mut()
        .update(viewport)
        .expect("the dashboard lays out");
}

/// Every element with class `class`, in document order.
pub fn by_class(doc: &Document, class: &str) -> Vec<NodeId> {
    let has = |node: &NodeId| {
        doc.attribute(*node, "class")
            .is_some_and(|names| names.split(' ').any(|name| name == class))
    };
    doc.elements().into_iter().filter(has).collect()
}

/// The border box of `node`.
pub fn rect(doc: &Document, node: NodeId) -> Rect {
    let found = doc
        .painted()
        .and_then(|painted| painted.border_box(node))
        .expect("laid out");
    [found.x, found.y, found.width, found.height]
}

/// The centre of the `nth` element with class `class`.
pub fn centre_of(mounted: &Mounted, class: &str, nth: usize) -> [f32; 2] {
    let doc = mounted.document.borrow();
    let [x, y, w, h] = rect(&doc, by_class(&doc, class)[nth]);
    [x + w / 2.0, y + h / 2.0]
}

/// A click: the pointer moves onto `point`, presses and releases, and the
/// document lays out again.
pub fn click(mounted: &Mounted, point: [f32; 2]) {
    Document::pointer_moved(&mounted.document, point);
    Document::pointer_pressed(&mounted.document, point);
    Document::pointer_released(&mounted.document, point);
    refresh(mounted);
}
