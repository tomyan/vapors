use std::rc::Rc;

use vapors_text::{Align, FontSystem, Layout};

use super::super::inline::InlineRun;
use super::TextCache;
use super::tests::run;

/// A run no other call names: update `update`'s `n`th.
fn other(update: usize, n: usize) -> InlineRun {
    run(&format!("{update} {n}"), Align::Start)
}

/// Updates after the first, each asking for one run more than the map
/// holds, so each sweeps at least once; after each call, `check`.
fn later_updates(cache: &mut TextCache, fonts: &mut FontSystem, check: &dyn Fn(&TextCache)) {
    for update in 1..4 {
        cache.begin(0);
        for n in 0..=cache.layouts.entries.len() {
            cache.layout(fonts, 1.0, &other(update, n), None);
            check(cache);
        }
    }
}

/// `text` laid out in a first update, then the layout `held` keeps
/// after `later_updates`, and the layout asked for again and how many
/// layouts that built; no unheld bytes allowed, so what nothing
/// holds goes at the first trim.
fn asked_again(text: &str, held: bool) -> (Option<Rc<Layout>>, Rc<Layout>, usize) {
    let (mut fonts, mut cache) = (FontSystem::bundle_only(), TextCache::with_cap(0));
    cache.begin(0);
    let first = cache.layout(&mut fonts, 1.0, &run(text, Align::Start), None);
    let first = held.then_some(first);
    later_updates(&mut cache, &mut fonts, &|_| {});
    cache.begin(0);
    let again = cache.layout(&mut fonts, 1.0, &run(text, Align::Start), None);
    (first, again, cache.built())
}

#[test]
fn a_layout_a_kept_part_holds_survives_updates_that_do_not_ask_for_it() {
    // Given, When
    let (first, again, built) = asked_again("held", true);

    // Then
    assert_eq!(built, 0);
    assert!(Rc::ptr_eq(&first.expect("held"), &again));
}

#[test]
fn a_layout_nothing_holds_is_gone_after_a_trim_with_a_zero_cap() {
    // Given, When
    let (_, _, built) = asked_again("dropped", false);

    // Then
    assert_eq!(built, 1);
}

// The bound on each map's bytes is tested on the map alone (text_kept_tests.rs).

#[test]
fn a_layout_reused_at_a_width_is_dropped_once_nothing_holds_it_with_a_zero_cap() {
    // Given
    let (mut fonts, mut cache) = (FontSystem::bundle_only(), TextCache::with_cap(0));
    let label = run("label", Align::Start);
    cache.begin(0);
    cache.layout(&mut fonts, 1.0, &label, None);
    cache.layout(&mut fonts, 1.0, &label, Some(500.0));

    // When
    later_updates(&mut cache, &mut fonts, &|_| {});

    // Then
    let first: Vec<_> = cache
        .layouts
        .entries
        .values()
        .filter(|entry| entry.asked == 1)
        .collect();
    assert_eq!(
        first.len(),
        0,
        "{} entries from update 1 survive",
        first.len()
    );
}

/// A first update showing `before` runs, then one showing `after`, the
/// first's layouts no longer held; `cap` unheld bytes allowed.
fn shown_then(before: usize, after: usize, cap: usize) -> (FontSystem, TextCache) {
    let (mut fonts, mut cache) = (FontSystem::bundle_only(), TextCache::with_cap(cap));
    let mut show = |cache: &mut TextCache, update: usize, count: usize| -> Vec<_> {
        (0..count)
            .map(|n| cache.layout(&mut fonts, 1.0, &other(update, n), None))
            .collect()
    };
    cache.begin(0);
    let first = show(&mut cache, 0, before);
    cache.begin(first.len());
    drop(first);
    show(&mut cache, 1, after);
    (fonts, cache)
}

#[test]
fn a_shaping_whose_layouts_are_still_asked_for_is_kept() {
    // Given: 30 runs shaped, then asked for again from their layouts, no cap
    let (mut fonts, mut cache) = (FontSystem::bundle_only(), TextCache::with_cap(0));
    let runs: Vec<_> = (0..30).map(|n| other(0, n)).collect();
    let mut ask = |cache: &mut TextCache| {
        for run in &runs {
            cache.layout(&mut fonts, 1.0, run, None);
        }
    };
    cache.begin(0);
    ask(&mut cache);
    cache.begin(30);
    ask(&mut cache);

    // When: the next update, the last paint having shown one of them
    cache.begin(1);

    // Then
    assert_eq!(cache.shapes.entries.len(), 30);
}

/// Runs shown in a first update, hidden for
/// one (`shown_then`), then asked for again; how many layouts and
/// shapings that built.
fn hidden_for_one_update(hidden: usize) -> (usize, usize) {
    let (mut fonts, mut cache) = shown_then(30, hidden, super::TEXT_CAP_BYTES);
    cache.begin(hidden);
    for n in 0..30 {
        cache.layout(&mut fonts, 1.0, &other(0, n), None);
    }
    (cache.built(), cache.shaped())
}

#[test]
fn runs_hidden_for_one_update_are_found_when_shown_again() {
    // Given, When: 30 shown, 2 shown, the 30 again
    let (built, shaped) = hidden_for_one_update(2);

    // Then
    assert_eq!((built, shaped), (0, 0));
}

#[test]
fn a_shrunk_documents_layouts_go_by_the_second_update_after_at_a_zero_cap() {
    // Given: 30 shown, then 2, then the same 2
    let (mut fonts, mut cache) = shown_then(30, 2, 0);
    cache.begin(2);
    for n in 0..2 {
        cache.layout(&mut fonts, 1.0, &other(1, n), None);
    }

    // When
    cache.begin(2);

    // Then
    assert_eq!(cache.layouts.entries.len(), 2);
    assert_eq!(cache.shapes.entries.len(), 2);
}

#[test]
fn a_shown_pages_shapings_survive_a_trim_so_a_new_width_shapes_nothing() {
    // Given: 30 runs laid out and held, as a paint holds them, with a zero cap
    let (mut fonts, mut cache) = (FontSystem::bundle_only(), TextCache::with_cap(0));
    let runs: Vec<_> = (0..30).map(|n| other(0, n)).collect();
    cache.begin(0);
    let _shown: Vec<_> = (runs.iter())
        .map(|run| cache.layout(&mut fonts, 1.0, run, None))
        .collect();

    // When: later updates that do not ask for them trim, then a narrow width
    later_updates(&mut cache, &mut fonts, &|_| {});
    cache.begin(30);
    for run in &runs {
        cache.layout(&mut fonts, 1.0, run, Some(10.0));
    }

    // Then
    assert_eq!(cache.shaped(), 0);
}
