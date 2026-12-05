//! A 3D scene node's local transform as the tree holds it
//! (docs/plans/one-tree.md, D1): a scene component sets it on its anchor
//! through [`Dom::set_scene_transform`](crate::Dom::set_scene_transform),
//! and the tree calls the anchor's sink
//! ([`Dom::watch_scene_transform`](crate::Dom::watch_scene_transform))
//! with each value that differs from the one it holds. The value is the
//! scene's own [`Transform`], which `Transform::new` checked, so the tree
//! never holds a non-finite field, a zero scale or a rotation that is not
//! unit.

use vapors_scene3d_model::Transform;

/// Called with an anchor's transform when a set gives another value
/// than the tree holds, before the set returns. After an `Err` the tree
/// holds no value for the anchor, so an equal set calls the sink again,
/// and every update is refused, naming the anchor and the message, while
/// the anchor is in the tree (as any refused call on it is).
pub type SceneTransformSink = Box<dyn FnMut(Transform) -> Result<(), String>>;
