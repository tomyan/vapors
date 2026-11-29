//! The many page (`pages/many_page.wisp`): a group of `count` meshes,
//! the group and its first mesh each moved by a signal, on a [`Stage`].

use super::many_page::{ManyPage, ManyPageProps};
use super::{Stage, square};
use vapors_scene3d::Transform;
use vapors_signals::Signal;

pub struct ManyRig {
    /// Moves the group.
    pub whole: Signal<Transform>,
    /// Moves the group's first mesh.
    pub one: Signal<Transform>,
    pub page: ManyPage,
    pub stage: Stage,
}

impl ManyRig {
    /// The page with `count` meshes, the document updated and asked
    /// whether it changed, the store's worlds computed, and the writes
    /// so far taken: what follows is measured alone.
    pub fn new(count: u32) -> Self {
        let stage = Stage::new();
        let whole = Signal::new(Transform::IDENTITY);
        let one = Signal::new(Transform::IDENTITY);
        let props = ManyPageProps {
            scene: Some(std::rc::Rc::clone(&stage.scene)),
            surface: Some(stage.surface.clone()),
            square: Some(square(&stage.meshes)),
            count,
            whole,
            one,
        };
        let body = stage.doc.borrow().body();
        let page = ManyPage::mount(&stage.doc, body, props);
        let rig = Self {
            whole,
            one,
            page,
            stage,
        };
        rig.settle();
        rig
    }

    fn settle(&self) {
        let mut doc = self.stage.doc.borrow_mut();
        doc.update(super::hits::VIEWPORT).expect("no refusal");
        doc.take_changed();
        doc.take_scene_transform_writes();
        self.stage.scene.borrow_mut().update();
    }

    /// The transform writes since the last take, whether the document
    /// has an update due, and how many world matrices the store
    /// recomputes.
    pub fn cost(&self) -> (usize, bool, usize) {
        let mut doc = self.stage.doc.borrow_mut();
        let writes = doc.take_scene_transform_writes();
        let recomputed = self.stage.scene.borrow_mut().update().len();
        (writes, doc.take_changed(), recomputed)
    }
}
