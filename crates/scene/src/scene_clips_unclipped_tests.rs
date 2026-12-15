//! A scene with no item under a clip keeps no list of its items' clips
//! (`display.rs` [`Scene`]): nearly every box paints unclipped, and the
//! list was an allocation for each. The list is made, with the earlier
//! items unclipped, when the first item is pushed under a clip.

use crate::{Clip, Color, Item, Quad, Rect, Scene};

fn quad() -> Item {
    Item::Quad(Quad::fill(Rect::new(0.0, 0.0, 1.0, 1.0), Color::default()))
}

fn clip(left: f32) -> Clip {
    Rect::new(left, 0.0, left + 4.0, 4.0).into()
}

/// A scene of `count` items pushed under no clip.
fn unclipped(count: usize) -> Scene {
    let mut scene = Scene::new();
    for _ in 0..count {
        scene.push(quad());
    }
    scene
}

#[test]
fn items_pushed_under_no_clip_keep_no_clip_list() {
    // Given, When
    let scene = unclipped(3);

    // Then: three unclipped items, and no list held for them
    assert_eq!(scene.clips().collect::<Vec<_>>(), [None; 3]);
    assert_eq!(scene.clips().len(), 3);
    assert_eq!(
        (scene.clip_at(0), scene.clip_at(2), scene.clip_at(3)),
        (None, None, None)
    );
    assert_eq!(scene.clip_of.capacity(), 0);
}

#[test]
fn a_clip_set_after_unclipped_items_clips_only_the_later_ones() {
    // Given
    let mut scene = unclipped(2);

    // When
    scene.set_rounded_clip(Some(clip(0.0)));
    scene.push(quad());
    scene.push(quad());

    // Then
    let clips: Vec<_> = scene.clips().collect();
    assert_eq!(clips, [None, None, Some(clip(0.0)), Some(clip(0.0))]);
    assert_eq!(
        (scene.clip_at(1), scene.clip_at(2)),
        (None, Some(clip(0.0)))
    );
}

#[test]
fn a_clip_lifted_and_set_again_clips_each_item_as_it_was_pushed() {
    // Given
    let mut scene = unclipped(1);
    scene.set_rounded_clip(Some(clip(0.0)));
    scene.push(quad());

    // When: lifted, then another set
    scene.set_rounded_clip(None);
    scene.push(quad());
    scene.set_rounded_clip(Some(clip(10.0)));
    scene.push(quad());

    // Then
    let clips: Vec<_> = scene.clips().collect();
    assert_eq!(clips, [None, Some(clip(0.0)), None, Some(clip(10.0))]);
}

#[test]
fn every_clip_set_at_once_clips_the_items_pushed_unclipped_before_it() {
    // Given
    let mut scene = unclipped(2);

    // When
    scene.set_every_clip(Some(clip(10.0)));
    scene.push(quad());

    // Then
    assert_eq!(scene.clips().collect::<Vec<_>>(), [Some(clip(10.0)); 3]);
}

#[test]
fn every_clip_cleared_at_once_leaves_no_item_clipped_and_no_list() {
    // Given: an unclipped item and a clipped one
    let mut scene = unclipped(1);
    scene.set_rounded_clip(Some(clip(0.0)));
    scene.push(quad());

    // When
    scene.set_every_clip(None);
    scene.push(quad());

    // Then
    assert_eq!(scene.clips().collect::<Vec<_>>(), [None; 3]);
    assert_eq!(scene.clip_of, [] as [u32; 0]);
}

#[test]
fn a_scene_with_no_clip_list_equals_one_whose_clips_were_cleared() {
    // Given: one never clipped, one clipped and then cleared
    let never = unclipped(2);
    let mut cleared = Scene::new();
    cleared.set_rounded_clip(Some(clip(0.0)));
    cleared.push(quad());
    cleared.push(quad());
    cleared.set_every_clip(None);

    // Then
    assert_eq!(never, cleared);
    assert_ne!(never, unclipped(3));
}
