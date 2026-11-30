//! What a `<Scene>` tells the document about hits on its surface
//! (docs/plans/css-for-3d.md C4): which mesh node each mesh anchor
//! holds, so a picked node is answered as its anchor. A moved node
//! needs no word from here: the document holds each transform and
//! tests the hover again itself (`transform.rs`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use vapors_dom::{HitAsk, HitSource, NodeId as ElementId};
use vapors_scene3d::{NodeId, PickAt, Scene, pick};
use vapors_signals::on_cleanup;

/// One scene's mesh anchors.
#[derive(Default)]
pub(crate) struct SceneHits {
    anchors: RefCell<HashMap<NodeId, ElementId>>,
}

impl SceneHits {
    /// Answers `node` as `anchor` until the current owner is disposed.
    pub(crate) fn name(self: &Rc<Self>, node: NodeId, anchor: ElementId) {
        self.anchors.borrow_mut().insert(node, anchor);
        let hits = Rc::clone(self);
        on_cleanup(move || {
            hits.anchors.borrow_mut().remove(&node);
        });
    }

    /// The anchor of `node`, when it is a mesh mounted by `<Mesh>`.
    pub(crate) fn anchor(&self, node: NodeId) -> Option<ElementId> {
        self.anchors.borrow().get(&node).copied()
    }
}

/// The source a `<Scene>` gives the document: the mesh `pick` finds
/// through the camera, as its anchor. A mesh whose anchor does not take
/// the pointer is passed over. A mesh no `<Mesh>` mounted (added to the
/// scene by the application) has no anchor: it blocks the pointer as it
/// is drawn, and a pick of it is answered as nothing, so the surface is
/// the target. A refused pick is the source's error, naming why.
pub(crate) fn hit_source(scene: Rc<RefCell<Scene>>, hits: Rc<SceneHits>) -> HitSource {
    Box::new(move |ask: HitAsk<'_>| {
        let at = PickAt {
            point: ask.point,
            size: ask.size,
        };
        let skip = |node| hits.anchor(node).is_some_and(|anchor| !(ask.takes)(anchor));
        let picked = pick(&mut scene.borrow_mut(), at, skip);
        let picked = picked.map_err(|error| format!("<Scene>: {error}"))?;
        Ok(picked.and_then(|node| hits.anchor(node)))
    })
}
