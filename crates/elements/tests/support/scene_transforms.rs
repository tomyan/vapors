//! Shared by the scene transform tests (docs/plans/one-tree.md, D1):
//! sinks that keep what they were called with, on the scene hits page.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{Dom, NodeId, SceneTransform};

use super::element;
use super::scene_hits_page::Page;

/// Each value a sink was called with.
pub type Seen = Rc<RefCell<Vec<SceneTransform>>>;

/// No rotation, unit scale, `x` along the x axis.
pub fn at(x: f32) -> SceneTransform {
    SceneTransform {
        translation: [x, 0.0, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
    }
}

impl Page {
    /// Watches `anchor`'s transform with a sink that keeps each value.
    pub fn watch_transform(&self, anchor: NodeId) -> Seen {
        let seen = Seen::default();
        let into = Rc::clone(&seen);
        let sink = move |value| {
            into.borrow_mut().push(value);
            Ok(())
        };
        self.doc
            .borrow_mut()
            .watch_scene_transform(anchor, Box::new(sink));
        seen
    }

    /// Watches `anchor`'s transform with a sink that fails with `error`.
    pub fn watch_failing(&self, anchor: NodeId, error: &'static str) -> Rc<RefCell<usize>> {
        let calls = Rc::new(RefCell::new(0));
        let count = Rc::clone(&calls);
        let sink = move |_| {
            *count.borrow_mut() += 1;
            Err(error.to_owned())
        };
        self.doc
            .borrow_mut()
            .watch_scene_transform(anchor, Box::new(sink));
        calls
    }

    /// An element with `tag` appended to `parent`.
    pub fn add(&self, parent: NodeId, tag: &str) -> NodeId {
        element(&mut self.doc.borrow_mut(), parent, tag, "")
    }

    /// `count` more meshes under the group, each watched.
    pub fn watched_meshes(&self, count: usize) -> Vec<(NodeId, Seen)> {
        (0..count)
            .map(|_| {
                let mesh = self.add(self.craft, "mesh");
                (mesh, self.watch_transform(mesh))
            })
            .collect()
    }

    pub fn set(&self, anchor: NodeId, value: SceneTransform) {
        self.doc.borrow_mut().set_scene_transform(anchor, value);
    }

    /// The transform writes since the last take.
    pub fn writes(&self) -> usize {
        self.doc.borrow_mut().take_scene_transform_writes()
    }

    /// Updates, then forgets that anything changed: what follows is
    /// measured alone.
    pub fn settle(&self) {
        self.update();
        self.doc.borrow_mut().take_changed();
        self.writes();
    }
}
