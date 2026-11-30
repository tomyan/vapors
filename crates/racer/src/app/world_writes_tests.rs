//! What a frame of the racer's world writes through the document
//! (docs/plans/one-tree.md, D1, bound B3): one transform write per
//! transform signal that changed, the car's and the camera's while
//! driving, and none once paused with the camera settled. The pointer
//! is nowhere, so a write leaves the document with no update due.
use super::Racer;

impl Racer {
    /// A frame's world writes: `elapsed` of driving, then the world
    /// shown. The transform writes it made, and whether the document has
    /// an update due after them.
    fn world_writes(&mut self, elapsed: f32) -> (usize, bool) {
        self.advance_elapsed(elapsed).expect("a frame of driving");
        let mut document = self.document.borrow_mut();
        document.take_changed();
        document.take_scene_transform_writes();
        drop(document);
        self.track
            .show(&self.run.race, &self.run.camera)
            .expect("shown");
        let mut document = self.document.borrow_mut();
        let writes = document.take_scene_transform_writes();
        (writes, document.take_changed())
    }
}

#[test]
fn a_frame_of_driving_writes_the_car_and_the_camera_and_no_update() {
    // Given: racing, the throttle held
    let mut racer = Racer::new();
    racer.command("toggle").unwrap();
    racer.run.driving.key("KeyW", true);
    racer.world_writes(0.05);

    // When
    let written = racer.world_writes(0.05);

    // Then: `car` and `look`; `world` is still
    assert_eq!(written, (2, false));
}

#[test]
fn a_paused_frame_with_the_camera_settled_writes_nothing() {
    // Given: the racer as it starts, paused
    let mut racer = Racer::new();
    racer.world_writes(0.0);

    // When
    let written = racer.world_writes(0.0);

    // Then
    assert_eq!(written, (0, false));
}
