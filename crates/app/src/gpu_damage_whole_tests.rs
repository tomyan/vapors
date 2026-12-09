//! Frames whose damage is not drawn as regions draw whole, name why in
//! `FrameCounts::drew`, and equal full draws: a change whose damage the
//! paint declined, and damage over `CUT_OVER`.

use vapors_dom::Dom;

use crate::gpu_damage_tests::{frames_equal_full_draws, put};
use crate::{Drew, WholeReason};

#[test]
fn gpu_a_change_whose_damage_is_declined_draws_whole_and_equals_a_full_draw() {
    // When: an overlay appended after the plot's last layer, which the
    // splice declines (`SpliceDecline::LayerUnanchored`)
    let drawn = frames_equal_full_draws(&[("overlay appended", &|p| put(p, |p| p.plot, "over"))]);

    // Then
    let (_, drew, decline, _) = drawn[0];
    assert_eq!(
        (drew, decline),
        (
            Drew::Whole(WholeReason::DamageUnknown),
            Some(vapors_elements::DamageDecline::OrderWalked)
        )
    );
}

#[test]
fn gpu_damage_over_the_cut_over_draws_whole_and_equals_a_full_draw() {
    // When: a tall block put in at the top of the body moves the plot and
    // every row down, so the damage, known, covers most of the target
    let drawn = frames_equal_full_draws(&[("block put in at the top", &|p| {
        let mut doc = p.doc.borrow_mut();
        let body = doc.body();
        let block = doc.create_element("div");
        doc.set_attribute(block, "style", "height: 120px; background-color: #e5e7eb;");
        let first = doc.children(body).first().copied();
        doc.insert_before(body, block, first);
    })]);

    // Then: the paint certified its damage (no decline), and the frame
    // drew whole because its regions passed `CUT_OVER`
    let (_, drew, decline, _) = drawn[0];
    let cut_over = Drew::Whole(WholeReason::CutOver);
    assert_eq!((drew, decline), (cut_over, None), "{drawn:#?}");
}
