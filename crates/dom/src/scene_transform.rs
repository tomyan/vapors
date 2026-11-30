//! A 3D scene node's local transform as the tree holds it
//! (docs/plans/one-tree.md, D1): a scene component sets it on its anchor
//! through [`Dom::set_scene_transform`](crate::Dom::set_scene_transform),
//! and the tree calls the anchor's sink
//! ([`Dom::watch_scene_transform`](crate::Dom::watch_scene_transform))
//! with each value that differs from the one it holds. Plain arrays:
//! this crate does not depend on the scene store, whose own type checks
//! them.

/// A local transform: its matrix is translation x rotation x scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneTransform {
    /// x, y, z.
    pub translation: [f32; 3],
    /// A quaternion: x, y, z, w.
    pub rotation: [f32; 4],
    /// x, y, z.
    pub scale: [f32; 3],
}

impl SceneTransform {
    /// Whether `other` has the same bits: what a tree compares to decide
    /// that a set changes nothing. `0.0` and `-0.0` differ, and so do a
    /// rotation `q` and `-q`, which turn alike: setting one over the
    /// other is one write that draws the same.
    #[must_use]
    pub fn same_bits(&self, other: &Self) -> bool {
        self.bits() == other.bits()
    }

    fn bits(&self) -> [u32; 10] {
        let [tx, ty, tz] = self.translation;
        let [rx, ry, rz, rw] = self.rotation;
        let [sx, sy, sz] = self.scale;
        [tx, ty, tz, rx, ry, rz, rw, sx, sy, sz].map(f32::to_bits)
    }
}

/// Called with an anchor's transform when a set gives another value
/// than the tree holds, before the set returns. After an `Err` the tree
/// holds no value for the anchor, so an equal set calls the sink again,
/// and every update is refused, naming the anchor and the message, while
/// the anchor is in the tree (as any refused call on it is).
pub type SceneTransformSink = Box<dyn FnMut(SceneTransform) -> Result<(), String>>;
