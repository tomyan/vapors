//! The store follows the document (docs/plans/one-tree.md, D1): for
//! every node a component mounted, the scene store's local transform
//! has the bits of the one the document holds for its anchor. Test
//! only, and one pass over the document's elements. A node the
//! application added to its own `Scene` has no anchor and is not held
//! to anything.

use vapors_elements::Document;
use vapors_scene3d::{Scene, Transform};
use vapors_scene3d_components::scene_node;

/// Panics naming the first anchored node whose store transform is not
/// the document's; how many nodes it compared.
pub fn assert_store_follows(doc: &Document, scene: &Scene) -> usize {
    let anchors = doc.elements().into_iter().filter_map(|anchor| {
        let node = scene_node(doc, anchor)?;
        // the scene's own anchor holds the root, which has no transform
        (doc.tag(anchor) != Some("scene")).then_some((anchor, node))
    });
    let mut compared = 0;
    for (anchor, node) in anchors {
        let stored = scene.transform(node).expect("an anchored node is live");
        let held = doc.scene_transform(anchor);
        assert!(
            held.is_some_and(|held| bits(&held) == bits(&stored)),
            "the store does not follow the document: <{}> {anchor:?} holds {held:?} and its scene node {node:?} has {stored:?}; only the anchor's transform sink may write an anchored node's transform (crates/scene3d-components/src/transform.rs)",
            doc.tag(anchor).unwrap_or_default()
        );
        compared += 1;
    }
    compared
}

/// Every float's bits: the sink writes the value the document holds
/// unchanged, so each float's bits match; 0.0 and -0.0 differ, and so do
/// a rotation q and -q.
fn bits(transform: &Transform) -> [u32; 10] {
    let [tx, ty, tz] = transform.translation().to_array();
    let [rx, ry, rz, rw] = transform.rotation().to_array();
    let [sx, sy, sz] = transform.scale().to_array();
    [tx, ty, tz, rx, ry, rz, rw, sx, sy, sz].map(f32::to_bits)
}
