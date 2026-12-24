//! A shrink seen at update s is freed at the start
//! of s + GRACE, whether or not anything trimmed before, unless the shown
//! count comes back; the bound holds at the update that frees it.

use std::rc::Rc;

use vapors_text::{Align, FontSystem, Layout};

use super::super::inline::InlineRun;
use super::tests::run;
use super::{TEXT_CAP_BYTES, TextCache};

/// A run no other call names: `group`'s `n`th.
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

/// 30 runs shown and held, then 2 shown and held in their place: the
/// update after that is the first to see the shrink. The full cap, so
/// nothing is over it and nothing trims before the shrink.
fn shrunk() -> (FontSystem, TextCache, Vec<Rc<Layout>>) {
    let (mut fonts, mut cache) = (
        FontSystem::bundle_only(),
        TextCache::with_cap(TEXT_CAP_BYTES),
    );
    cache.begin(0);
    let page = show(&mut cache, &mut fonts, 0, 30);
    cache.begin(30);
    drop(page);
    let kept = show(&mut cache, &mut fonts, 1, 2);
    (fonts, cache, kept)
}

/// `updates` update starts, the last paint having shown `shown`.
fn updates(cache: &mut TextCache, shown: usize, updates: usize) {
    for _ in 0..updates {
        cache.begin(shown);
    }
}

#[test]
fn a_shrink_with_no_trim_before_keeps_the_hidden_text_through_the_update_that_sees_it_and_three_more()
 {
    // Given
    let (_fonts, mut cache, _kept) = shrunk();

    // When: the update that sees the shrink, and three more; an idle app
    // starts no update, so this is also all an idle app ever frees
    updates(&mut cache, 2, 4);

    // Then
    assert_eq!(cache.layouts.entries.len(), 32);
}

#[test]
fn a_shrink_with_no_trim_before_frees_the_hidden_text_at_the_fourth_update_after_the_one_that_sees_it()
 {
    // Given
    let (_fonts, mut cache, _kept) = shrunk();

    // When
    updates(&mut cache, 2, 5);

    // Then
    assert_eq!(
        (cache.layouts.entries.len(), cache.shapes.entries.len()),
        (2, 2)
    );
}

#[test]
fn a_permanent_shrink_keeps_only_held_text_and_text_asked_since() {
    // Given: three runs asked, not held, at the update that sees the shrink
    let (mut fonts, mut cache, _kept) = shrunk();
    cache.begin(2);
    drop(show(&mut cache, &mut fonts, 2, 3));

    // When
    updates(&mut cache, 2, 4);

    // Then
    assert_eq!(
        (cache.layouts.entries.len(), cache.shapes.entries.len()),
        (5, 5)
    );
}

#[test]
fn a_shrink_the_shown_count_comes_back_from_frees_nothing() {
    // Given: the shrink seen, then the shown count back at the peak, the hidden runs never asked again
    let (_fonts, mut cache, _kept) = shrunk();
    cache.begin(2);

    // When: past the update a standing shrink would be freed at
    updates(&mut cache, 30, 6);

    // Then
    assert_eq!(cache.layouts.entries.len(), 32);
}

#[test]
fn the_update_that_frees_a_shrink_also_trims_what_two_updates_before_left_over_the_cap() {
    // Given: a cap of 20,000 bytes; a shrink seen at update s; at s + 2, forty runs asked and let go
    let (mut fonts, mut cache) = (FontSystem::bundle_only(), TextCache::with_cap(20_000));
    cache.begin(0);
    let page = show(&mut cache, &mut fonts, 0, 30);
    cache.begin(30);
    drop(page);
    let _kept = show(&mut cache, &mut fonts, 1, 2);
    updates(&mut cache, 2, 3);
    drop(show(&mut cache, &mut fonts, 2, 40));

    // When: s + 3 asks nothing, then s + 4 frees the shrink
    updates(&mut cache, 2, 2);

    // Then: no more than the cap unheld, the last two updates having asked for nothing
    let unheld = cache.unheld_bytes();
    assert!(unheld <= 20_000, "{unheld} unheld bytes");
}
