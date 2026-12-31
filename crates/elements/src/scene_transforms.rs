//! The local transform of each scene anchor and its sink
//! (`Dom::set_scene_transform`, `Dom::watch_scene_transform`;
//! docs/plans/one-tree.md, D1). The document holds the value; the sink,
//! the only writer of the scene store's copy, is called inside the set
//! with each value whose bits differ. A set marks no update due: a
//! transform set from a prop does not depend on the cascade. Only the
//! hover under a pointer over the anchor's scene is tested again.

use vapors_dom::{NodeId, SceneTransformSink};
use vapors_scene3d_model::Transform;

use crate::check::describe;
use crate::document::Document;

/// The tags of the anchors that hold a transform: every scene node
/// component's but `scene`, whose node is the store's root.
const TAGS: [&str; 4] = ["group", "mesh", "camera", "light"];

const NO_SCENE_NODE: &str = "only a 3D scene `group`, `mesh`, `camera` or `light` anchor has a transform; call it with the node component's own anchor";

/// One anchor's transform.
#[derive(Default)]
struct Entry {
    /// What the sink last took; before the watch, what was last set.
    held: Option<Transform>,
    sink: Option<SceneTransformSink>,
}

/// Every scene anchor's transform, and the sink calls that succeeded.
#[derive(Default)]
pub(crate) struct SceneTransforms {
    entries: crate::node_map::NodeMap<Entry>,
    /// Since the last `Document::take_scene_transform_writes`. Not in
    /// `UpdateCounts`, which an update resets: a frame that only moves a
    /// node runs none.
    writes: usize,
}

impl SceneTransforms {
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Drops `anchor`'s transform and sink: it is being removed.
    pub(crate) fn forget(&mut self, anchor: NodeId) {
        self.entries.remove(&anchor);
    }
}

impl Document {
    /// Holds `value` for `anchor` and calls its sink when the bits
    /// differ from the held one; before the watch, keeps it for the
    /// watch. Refused on any node but a scene node's anchor.
    /// A compact row's member is made ordinary first, so the watch and a
    /// refusal's description of it (`check.rs` `describe`) are a node's.
    pub(crate) fn set_transform(&mut self, anchor: NodeId, value: Transform) {
        self.make_ordinary_for(anchor, "set_scene_transform");
        if !self.holds_transform(anchor, "set_scene_transform") {
            return self.refuse_transform(anchor, "set_scene_transform", NO_SCENE_NODE);
        }
        let entry = self.scene_transforms.entries.entry(anchor).or_default();
        if entry.held.is_some_and(|held| same_bits(&held, &value)) {
            return;
        }
        if entry.sink.is_none() {
            entry.held = Some(value);
            return;
        }
        self.write_transform(anchor, value);
    }

    /// Keeps `sink` for `anchor` and gives it the value set before now,
    /// if one was. Refused on any node but a scene node's anchor, and on
    /// one already watched.
    pub(crate) fn watch_transform(&mut self, anchor: NodeId, sink: SceneTransformSink) {
        // as for set_transform: a compact member is made ordinary first
        self.make_ordinary_for(anchor, "watch_scene_transform");
        if let Some(why) = self.unwatchable_transform(anchor) {
            return self.refuse_transform(anchor, "watch_scene_transform", why);
        }
        let entry = self.scene_transforms.entries.entry(anchor).or_default();
        entry.sink = Some(sink);
        if let Some(kept) = entry.held.take() {
            self.write_transform(anchor, kept);
        }
    }

    /// The transform the document holds for `anchor`: the last its sink
    /// took, or, before the watch, the last set. `None` for a node with
    /// none, and after a sink's error until a set succeeds.
    #[must_use]
    pub fn scene_transform(&self, anchor: NodeId) -> Option<Transform> {
        self.scene_transforms.entries.get(&anchor)?.held
    }

    /// How many transforms were written to their sinks since the last
    /// call: one per set that changed a watched anchor's value. Counted
    /// across updates, as a frame that only moves a scene node runs no
    /// update.
    pub fn take_scene_transform_writes(&mut self) -> usize {
        std::mem::take(&mut self.scene_transforms.writes)
    }

    /// Calls `anchor`'s sink with `value`. Taken, the document holds it,
    /// and the hover is tested again when the pointer is over the
    /// anchor's scene. Refused, the document holds nothing for the
    /// anchor, so an equal set tries again, and every update fails while
    /// the anchor is in the tree, as for any refusal kept on it.
    fn write_transform(&mut self, anchor: NodeId, value: Transform) {
        let transforms = &mut self.scene_transforms;
        let entry = (transforms.entries.get_mut(&anchor)).expect("the caller made the entry");
        let sink = entry.sink.as_mut().expect("the caller found the sink");
        match sink(value) {
            Ok(()) => {
                entry.held = Some(value);
                transforms.writes += 1;
                self.hits_moved_within(anchor);
            }
            Err(error) => {
                entry.held = None;
                self.transform_not_applied(anchor, &error);
            }
        }
    }

    /// Whether `anchor` is a scene node's anchor.
    fn holds_transform(&self, anchor: NodeId, call: &str) -> bool {
        let element = self.arena.get(anchor, call).element();
        element.is_some_and(|element| TAGS.iter().any(|tag| element.tag == *tag))
    }

    /// Why `anchor` cannot be watched; `None` when it can.
    fn unwatchable_transform(&self, anchor: NodeId) -> Option<&'static str> {
        if !self.holds_transform(anchor, "watch_scene_transform") {
            return Some(NO_SCENE_NODE);
        }
        let entry = self.scene_transforms.entries.get(&anchor)?;
        entry.sink.is_some().then_some(
            "it is already watched, so two components would write one node's transform; mount one component per anchor",
        )
    }

    fn refuse_transform(&mut self, anchor: NodeId, call: &str, why: &str) {
        let element = describe(&self.arena, anchor);
        self.refuse(anchor, format!("{call} on {element}: {why}"));
    }

    /// Keeps a sink's error on `anchor` once: the message names no
    /// value, so a sink failing on every frame adds one refusal.
    fn transform_not_applied(&mut self, anchor: NodeId, error: &str) {
        let element = describe(&self.arena, anchor);
        let refusal = format!("{element}: its transform was not applied: {error}");
        if !(self.element_mut(anchor, "set_scene_transform").refused).contains(&refusal) {
            self.refuse(anchor, refusal);
        }
    }
}

/// Whether `a` and `b` have the same bits: what the document compares to
/// decide that a set changes nothing. `0.0` and `-0.0` differ, and so do
/// a rotation `q` and `-q`, which turn alike: setting one over the other
/// is one write that draws the same.
fn same_bits(a: &Transform, b: &Transform) -> bool {
    bits(a) == bits(b)
}

fn bits(transform: &Transform) -> [u32; 10] {
    let [tx, ty, tz] = transform.translation().to_array();
    let [rx, ry, rz, rw] = transform.rotation().to_array();
    let [sx, sy, sz] = transform.scale().to_array();
    [tx, ty, tz, rx, ry, rz, rw, sx, sy, sz].map(f32::to_bits)
}
