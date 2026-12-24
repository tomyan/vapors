//! Each entry counted once, by its own estimate;
//! the shapings of layouts the paint holds kept by the trim and counted
//! as held, by the trim and by the measurement alike.

use std::rc::Rc;

use vapors_text::{Align, FontSystem, Layout};

use super::super::inline::InlineRun;
use super::tests::run;
use super::super::text_estimate::{layout_estimate, shaping_estimate};
use super::{TEXT_CAP_BYTES, TextCache};

/// A run no other call names: `group`'s `n`th.
fn named(group: usize, n: usize) -> InlineRun {
    run(&format!("{group} {n}"), Align::Start)
}

fn show(
    cache: &mut TextCache,
    fonts: &mut FontSystem,
    group: usize,
    width: Option<f32>,
) -> Vec<Rc<Layout>> {
    (0..10)
        .map(|n| cache.layout(fonts, 1.0, &named(group, n), width))
        .collect()
}

/// Three update starts, each showing ten.
fn three_updates(cache: &mut TextCache) {
    for _ in 0..3 {
        cache.begin(10);
    }
}

#[test]
fn a_kept_layout_holds_no_shaping_and_each_entry_is_counted_once_by_its_own_estimate() {
    // Given
    let (mut fonts, mut cache) = (
        FontSystem::bundle_only(),
        TextCache::with_cap(TEXT_CAP_BYTES),
    );
    cache.begin(0);
    let _shown = show(&mut cache, &mut fonts, 0, None);

    // When
    cache.begin(10);

    // Then: only the map holds each shaping; the kept bytes are a layout's and a shaping's estimate per run
    assert!(
        cache
            .shapes
            .entries
            .values()
            .all(|e| Rc::strong_count(&e.value) == 1)
    );
    let expected: usize = (0..10)
        .map(|n| named(0, n).text)
        .map(|text| layout_estimate(&text) + shaping_estimate(&text))
        .sum();
    assert_eq!(cache.kept_bytes(), expected);
}

#[test]
fn a_trim_keeps_held_layouts_shapings_and_drops_an_old_unheld_ones() {
    // Given: ten runs held, ten not, with no unheld bytes allowed
    let (mut fonts, mut cache) = (FontSystem::bundle_only(), TextCache::with_cap(0));
    cache.begin(0);
    let _held = show(&mut cache, &mut fonts, 0, None);
    drop(show(&mut cache, &mut fonts, 1, None));

    // When: two updates later, each trimming
    three_updates(&mut cache);

    // Then
    assert_eq!(
        (cache.layouts.entries.len(), cache.shapes.entries.len()),
        (10, 10)
    );
}

#[test]
fn a_shaping_held_through_a_second_widths_layout_counts_as_held_in_the_measurement() {
    // Given: ten runs laid out unbroken and let go, then held at a width that breaks them; no unheld bytes allowed
    let (mut fonts, mut cache) = (FontSystem::bundle_only(), TextCache::with_cap(0));
    cache.begin(0);
    drop(show(&mut cache, &mut fonts, 0, None));
    let _held = show(&mut cache, &mut fonts, 0, Some(1.0));

    // When: the unbroken layouts trimmed away
    three_updates(&mut cache);

    // Then: what is left is held, the shapings through the held layouts
    assert_eq!(
        (cache.layouts.entries.len(), cache.shapes.entries.len()),
        (10, 10)
    );
    assert_eq!(cache.unheld_bytes(), 0);
}
