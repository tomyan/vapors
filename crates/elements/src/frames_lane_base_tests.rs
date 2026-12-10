//! What a framed lane's base (`LaneBase`) holds after rows of a list
//! that clips its content are removed or put in (entry 321, slice 5):
//! the container keeps its frame, its top and its clip's left, top and
//! width, radii and rounding box; only its clip's bottom follows its rows.
//! The damage band (`paint_partial_damage.rs`) relies on this.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use super::LaneBase;
use crate::document::Document;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
    scale: 1.0,
};

/// A header above a list of 100 rows, 20px each, that hides its
/// overflow and rounds its corners, as the dashboard's orders card does;
/// updated once. The list and its rows.
fn clipped_list() -> (Document, NodeId, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let css = "body { margin: 0; } .head { height: 40px; } \
        .list { overflow: hidden; border-radius: 12px; } .row { height: 20px; }";
    doc.add_stylesheet("p.css", css).expect("parses");
    let body = doc.body();
    let head = doc.create_element("div");
    doc.set_attribute(head, "class", "head");
    doc.append(body, head);
    let list = doc.create_element("div");
    doc.set_attribute(list, "class", "list");
    doc.append(body, list);
    let rows: Vec<NodeId> = (0..100)
        .map(|_| {
            let row = doc.create_element("div");
            doc.set_attribute(row, "class", "row");
            doc.append(list, row);
            row
        })
        .collect();
    doc.update(VIEWPORT).expect("updates");
    (doc, list, rows)
}

/// The one framed lane's base.
fn base(doc: &Document) -> LaneBase {
    let frames = &doc.painted.as_ref().expect("painted").frames;
    assert_eq!(
        frames.lanes.bases.len(),
        1,
        "one framed lane: {:?}",
        frames.lanes.bases
    );
    *frames.lanes.bases.values().next().expect("a framed lane")
}

/// `after` differs from `before` only in its clip's height, by `grown`.
fn only_the_clip_bottom_moved(before: LaneBase, after: LaneBase, grown: f32) {
    let (old, new) = (
        before.inner.expect("clipped"),
        after.inner.expect("clipped"),
    );
    assert_eq!((before.parent, before.origin), (after.parent, after.origin));
    assert_eq!((old.x, old.y, old.width), (new.x, new.y, new.width));
    assert_eq!(before.rounding, after.rounding);
    assert_eq!(new.height - old.height, grown);
}

#[test]
fn removing_rows_moves_only_the_clips_bottom() {
    // Given
    let (mut doc, list, rows) = clipped_list();
    let before = base(&doc);

    // When: two rows apart removed, one in view
    doc.remove(rows[3]);
    doc.remove(rows[60]);
    doc.update(VIEWPORT).expect("updates");

    // Then
    assert_eq!(doc.children(list).len(), 98);
    only_the_clip_bottom_moved(before, base(&doc), -40.0);
}

#[test]
fn putting_rows_in_moves_only_the_clips_bottom() {
    // Given
    let (mut doc, list, rows) = clipped_list();
    let before = base(&doc);

    // When
    let row = doc.create_element("div");
    doc.set_attribute(row, "class", "row");
    doc.insert_before(list, row, Some(rows[3]));
    doc.update(VIEWPORT).expect("updates");

    // Then
    only_the_clip_bottom_moved(before, base(&doc), 20.0);
}
