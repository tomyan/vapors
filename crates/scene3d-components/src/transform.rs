//! A node component's transform, held by the document
//! (docs/plans/one-tree.md, D1): each value of the `transform` signal is
//! set on the component's anchor (`Dom::set_scene_transform`), and the
//! anchor's sink, called by the document inside that set when the value
//! changed, is the only writer of the mounted node's transform in the
//! scene store after mount. At mount the store's `add` is given the
//! signal's first value, and the sink then writes the same value; if
//! that first write fails, the store holds the added value and the
//! document none, and every update is refused naming the component. A node the application added to its own `Scene` has no
//! anchor, and its transform is the application's to write.

use crate::placement::Placement;
use std::cell::RefCell;
use std::fmt::Display;
use std::rc::Rc;
use vapors_dom::{Dom, NodeId as ElementId, SceneTransform, SceneTransformSink};
use vapors_scene3d::{Quat, SceneError, Transform, Vec3};
use vapors_signals::{Effect, ReadSignal};

/// Sets each value of `transform` on `anchor`, whose sink
/// ([`transform_sink`], watched before this) writes the node. The
/// document is held weakly, as the effect may outlive it: with the
/// document gone its anchor is gone, and nothing holds the transform.
pub(crate) fn follow_transform(
    dom: &Rc<RefCell<dyn Dom>>,
    anchor: ElementId,
    transform: ReadSignal<Transform>,
) {
    let dom = Rc::downgrade(dom);
    Effect::new(move || {
        let value = value_of(&transform.get());
        if let Some(dom) = dom.upgrade() {
            dom.borrow_mut().set_scene_transform(anchor, value);
        }
    });
}

/// Writes each transform the document reports to `placement`'s node,
/// asking its surface for a frame first: when that is refused the node
/// is left as drawn. An error names `component`; the document keeps it
/// and fails every update while the anchor is in the tree. Called inside the document's borrow, so
/// it never panics and never touches the document: a scene borrowed
/// already (a render or a pick in progress) is an error too.
pub(crate) fn transform_sink(component: &'static str, placement: Placement) -> SceneTransformSink {
    Box::new(move |value| {
        let failed = |error: &dyn Display| format!("<{component}>: {error}");
        let local = transform_of(value).map_err(|e| failed(&e))?;
        let mut scene = placement
            .scene
            .try_borrow_mut()
            .map_err(|_| failed(&BORROWED))?;
        placement.surface.invalidate().map_err(|e| failed(&e))?;
        scene
            .set_transform(placement.node, local)
            .map_err(|e| failed(&e))
    })
}

const BORROWED: &str = "its transform was set while the scene is borrowed (its renderer or a hit test is reading it); set the transform signal from an event handler, a task or an effect, not from inside the scene's render";

/// `local` as the plain value the document holds.
pub(crate) fn value_of(local: &Transform) -> SceneTransform {
    SceneTransform {
        translation: local.translation().to_array(),
        rotation: local.rotation().to_array(),
        scale: local.scale().to_array(),
    }
}

/// `value` as the store's transform.
///
/// # Errors
///
/// What `Transform::new` refuses. A value made by [`value_of`] is not.
fn transform_of(value: SceneTransform) -> Result<Transform, SceneError> {
    Transform::new(
        Vec3::from_array(value.translation),
        Quat::from_array(value.rotation),
        Vec3::from_array(value.scale),
    )
}
