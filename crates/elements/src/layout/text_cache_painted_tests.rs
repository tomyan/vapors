//! Told the paint that hid text, the cache trims the unheld text to a
//! quarter of the cap before any further update, and keeps every layout
//! the paint holds.

use std::rc::Rc;

use vapors_text::{Align, FontSystem, Layout};

use super::super::inline::InlineRun;
use super::tests::run;
use super::{TEXT_CAP_BYTES, TextCache};

fn named(group: usize, n: usize) -> InlineRun {
    run(&format!("{group} {n}"), Align::Start)
}

fn show(
    cache: &mut TextCache,
    fonts: &mut FontSystem,
    group: usize,
    count: usize,
) -> Vec<Rc<Layout>> {
    (0..count)
        .map(|n| cache.layout(fonts, 1.0, &named(group, n), None))
        .collect()
}

/// 30 runs and 2 more shown and held, then an update that asks for
/// none of them while the 30 are let go, with the cap set to the unheld
/// bytes that leaves: the 30 hidden runs are within the cap, and over a
/// quarter of it. The 2 kept were asked before this update, so only
/// their being held keeps them through a trim of what it did not ask.
fn hidden_within_the_cap() -> (FontSystem, TextCache, Vec<Rc<Layout>>, usize) {
    let (mut fonts, mut cache) = (
        FontSystem::bundle_only(),
        TextCache::with_cap(TEXT_CAP_BYTES),
    );
    cache.begin(0);
    let page = show(&mut cache, &mut fonts, 0, 30);
    let kept = show(&mut cache, &mut fonts, 1, 2);
    cache.begin(32);
    drop(page);
    let unheld = cache.unheld_bytes();
    cache.set_cap(unheld);
    (fonts, cache, kept, unheld)
}

#[test]
fn the_paint_that_hides_text_trims_the_unheld_text_to_a_quarter_of_the_cap() {
    // Given
    let (_fonts, mut cache, _kept, unheld) = hidden_within_the_cap();

    // When
    cache.painted(2);

    // Then
    assert!(
        cache.unheld_bytes() <= unheld / 4,
        "{} of {unheld}",
        cache.unheld_bytes()
    );
}

#[test]
fn the_paint_that_hides_text_keeps_every_layout_the_paint_holds() {
    // Given
    let (mut fonts, mut cache, kept, _unheld) = hidden_within_the_cap();

    // When
    cache.painted(2);

    // Then
    cache.begin(2);
    for (n, layout) in kept.iter().enumerate() {
        let again = cache.layout(&mut fonts, 1.0, &named(1, n), None);
        assert!(Rc::ptr_eq(layout, &again), "held layout {n} was rebuilt");
    }
    assert_eq!(cache.built(), 0);
}

#[test]
fn a_paint_that_hides_nothing_trims_nothing() {
    // Given: 30 runs held and 5 let go in a first update, an update that
    // asks for none of them, and the cap at 0, so any trim takes the 5
    let (mut fonts, mut cache) = (
        FontSystem::bundle_only(),
        TextCache::with_cap(TEXT_CAP_BYTES),
    );
    cache.begin(0);
    let _page = show(&mut cache, &mut fonts, 0, 30);
    drop(show(&mut cache, &mut fonts, 1, 5));
    cache.begin(30);
    cache.set_cap(0);
    let before = cache.kept_counts();

    // When
    cache.painted(30);

    // Then
    assert_eq!(cache.kept_counts(), before);
}
