//! A trim earlier in the update whose paint hides text, at the update's
//! start or at an insert over the cap, does not shield the hidden text
//! from the paint's trim: what the paint stopped holding is trimmed to a
//! quarter of the cap (16 MiB at the 64 MiB cap; a small cap here), and
//! the text this update asked for and every layout the paint shows are
//! kept.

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

/// Where the earlier trim of the hiding update runs.
#[derive(Clone, Copy)]
enum EarlierTrim {
    /// The update's start, over the cap.
    Begin,
    /// An insert over the cap, after the update asked for runs it holds.
    Insert,
}

/// After the hiding update's paint is kept: the cache, the 2 layouts the
/// paint shows, and the cap (the page's bytes).
struct Hidden {
    fonts: FontSystem,
    cache: TextCache,
    shown: Vec<Rc<Layout>>,
    cap: usize,
}

/// Update 1 shows a page of 30 runs and 2 more. Update 2 is over a cap
/// of the page's bytes at `earlier`, where the old paint still holds the
/// page; it asks for 3 runs (group 2) and, for an insert trim, 1 more
/// (group 3), lets them go, and its paint shows only the 2.
fn hidden_after(earlier: EarlierTrim) -> Hidden {
    let (mut fonts, mut cache) = (
        FontSystem::bundle_only(),
        TextCache::with_cap(TEXT_CAP_BYTES),
    );
    cache.begin(0);
    let page = show(&mut cache, &mut fonts, 0, 30);
    let cap = cache.kept_bytes();
    let shown = show(&mut cache, &mut fonts, 1, 2);
    let asked = match earlier {
        EarlierTrim::Begin => {
            cache.set_cap(cap);
            cache.begin(32);
            show(&mut cache, &mut fonts, 2, 3)
        }
        EarlierTrim::Insert => {
            cache.begin(32);
            let asked = show(&mut cache, &mut fonts, 2, 3);
            cache.set_cap(cap);
            drop(show(&mut cache, &mut fonts, 3, 1));
            asked
        }
    };
    drop((asked, page));
    cache.painted(2);
    Hidden {
        fonts,
        cache,
        shown,
        cap,
    }
}

fn assert_trimmed_to_a_quarter(earlier: EarlierTrim) {
    // When
    let hidden = hidden_after(earlier);

    // Then
    let unheld = hidden.cache.unheld_bytes();
    assert!(
        unheld <= hidden.cap / 4,
        "{unheld} unheld bytes after the hiding paint, over a quarter of the cap {}",
        hidden.cap
    );
}

fn assert_asked_and_shown_kept(earlier: EarlierTrim) {
    // Given
    let Hidden {
        mut fonts,
        mut cache,
        shown,
        ..
    } = hidden_after(earlier);
    let (built, shaped) = (cache.built(), cache.shaped());

    // When: the same update asks again for what it asked and shows
    let again = show(&mut cache, &mut fonts, 1, 2);
    drop(show(&mut cache, &mut fonts, 2, 3));

    // Then
    for (n, (layout, again)) in shown.iter().zip(&again).enumerate() {
        assert!(Rc::ptr_eq(layout, again), "shown layout {n} was rebuilt");
    }
    assert_eq!(
        cache.built(),
        built,
        "a layout asked for this update was rebuilt"
    );
    assert_eq!(
        cache.shaped(),
        shaped,
        "a run asked for this update was shaped again"
    );
}

#[test]
fn a_trim_at_the_hiding_updates_start_does_not_keep_the_hidden_text() {
    assert_trimmed_to_a_quarter(EarlierTrim::Begin);
}

#[test]
fn an_insert_trim_in_the_hiding_update_does_not_keep_the_hidden_text() {
    assert_trimmed_to_a_quarter(EarlierTrim::Insert);
}

#[test]
fn after_a_start_trim_the_hiding_paint_keeps_what_the_update_asked_for_and_shows() {
    assert_asked_and_shown_kept(EarlierTrim::Begin);
}

#[test]
fn after_an_insert_trim_the_hiding_paint_keeps_what_the_update_asked_for_and_shows() {
    assert_asked_and_shown_kept(EarlierTrim::Insert);
}
